package com.manbitna.app.ui.components

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Build
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.Image
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import java.io.ByteArrayOutputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class ProfilePhotoDraft {
    var jpeg: String? by mutableStateOf(null)
        internal set
    var loading: Boolean by mutableStateOf(false)
        internal set
}

@Composable
fun MbProfilePhotoPicker(draft: ProfilePhotoDraft) {
    val resolver = LocalContext.current.contentResolver
    val scope = rememberCoroutineScope()
    var invalid by remember { mutableStateOf(false) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) {
            draft.loading = true
            invalid = false
            scope.launch {
                try {
                    val jpeg = withContext(Dispatchers.IO) { runCatching { portraitJpeg(resolver, uri) }.getOrNull() }
                    if (jpeg == null) invalid = true else draft.jpeg = jpeg
                } finally {
                    draft.loading = false
                }
            }
        }
    }
    Column {
        MbButton(
            text = stringResource(R.string.profile_photo_optional),
            onClick = { picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) },
            variant = MbButtonVariant.Secondary,
            loading = draft.loading,
        )
        if (draft.jpeg != null && !draft.loading) {
            MbProfilePortrait("", draft.jpeg)
            MbButton(
                text = stringResource(R.string.profile_photo_remove),
                onClick = { draft.jpeg = null; invalid = false },
                variant = MbButtonVariant.Quiet,
            )
        }
    }
    if (invalid) {
        MbBanner(kind = MbBannerKind.Error, text = stringResource(R.string.profile_photo_invalid))
    }
}

@Composable
fun MbProfilePhotoEditor(hasPhoto: Boolean, onSave: suspend (String?) -> Boolean) {
    val draft = remember { ProfilePhotoDraft() }
    val scope = rememberCoroutineScope()
    var saving by remember { mutableStateOf(false) }
    fun save(photo: String?) {
        saving = true
        scope.launch {
            try {
                if (onSave(photo)) draft.jpeg = null
            } finally {
                saving = false
            }
        }
    }
    Column {
        MbProfilePhotoPicker(draft)
        if (draft.jpeg != null) {
            MbButton(
                text = stringResource(R.string.profile_photo_save),
                onClick = { save(draft.jpeg) },
                loading = saving,
                enabled = !draft.loading,
            )
        } else if (hasPhoto) {
            MbButton(
                text = stringResource(R.string.profile_photo_remove),
                onClick = { save(null) },
                variant = MbButtonVariant.Quiet,
                loading = saving,
                enabled = !draft.loading,
            )
        }
    }
}

@Composable
fun MbProfilePortrait(name: String, photo: String?, modifier: Modifier = Modifier) {
    val bitmap = remember(photo) {
        photo?.let { encoded ->
            runCatching {
                val bytes = Base64.decode(encoded, Base64.DEFAULT)
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
            }.getOrNull()
        }
    }
    if (bitmap == null) {
        MbAvatar(name, modifier, size = 56.dp)
    } else {
        Image(bitmap, null, modifier.size(56.dp).clip(CircleShape), contentScale = ContentScale.Crop)
    }
}

private const val PORTRAIT_SIZE = 384
private const val PORTRAIT_BYTES = 96 * 1024

private fun portraitJpeg(resolver: ContentResolver, uri: Uri): String? {
    val bitmap = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(resolver, uri)) { decoder, info, _ ->
            val largest = maxOf(info.size.width, info.size.height)
            if (largest > PORTRAIT_SIZE) {
                decoder.setTargetSize(
                    (info.size.width.toLong() * PORTRAIT_SIZE / largest).toInt().coerceAtLeast(1),
                    (info.size.height.toLong() * PORTRAIT_SIZE / largest).toInt().coerceAtLeast(1),
                )
            }
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        }
    } else {
        val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        resolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, options) }
        val largest = maxOf(options.outWidth, options.outHeight)
        if (largest <= 0) return null
        options.inJustDecodeBounds = false
        options.inSampleSize = Integer.highestOneBit((largest / PORTRAIT_SIZE).coerceAtLeast(1))
        resolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, options) } ?: return null
    }
    val largest = maxOf(bitmap.width, bitmap.height)
    val scaled = if (largest > PORTRAIT_SIZE) Bitmap.createScaledBitmap(
        bitmap,
        (bitmap.width * PORTRAIT_SIZE / largest).coerceAtLeast(1),
        (bitmap.height * PORTRAIT_SIZE / largest).coerceAtLeast(1),
        true,
    ) else bitmap
    val output = ByteArrayOutputStream()
    if (!scaled.compress(Bitmap.CompressFormat.JPEG, 82, output) || output.size() > PORTRAIT_BYTES) return null
    return Base64.encodeToString(output.toByteArray(), Base64.NO_WRAP)
}
