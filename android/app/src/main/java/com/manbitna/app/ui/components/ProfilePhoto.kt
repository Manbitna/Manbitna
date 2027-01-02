package com.manbitna.app.ui.components

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.ContentResolver
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Build
import android.util.Base64
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import java.io.File
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.ui.Alignment
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens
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
import androidx.compose.runtime.saveable.rememberSaveable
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

/** The portrait is the control: tap to pick a photo, or to change or remove the one there is (024 FR-010). */
@Composable
fun MbProfilePhotoPicker(
    draft: ProfilePhotoDraft,
    name: String = "",
    photo: String? = null,
    saving: Boolean = false,
    onRemove: (() -> Unit)? = null,
    hasCamera: Boolean? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val context = LocalContext.current
    val resolver = context.contentResolver
    val scope = rememberCoroutineScope()
    val cameraAvailable = hasCamera ?: remember(context) {
        context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY)
    }
    var errorRes by remember { mutableStateOf<Int?>(null) }
    var choosing by remember { mutableStateOf(false) }
    var pendingCameraPath by rememberSaveable { mutableStateOf<String?>(null) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) {
            draft.loading = true
            errorRes = null
            scope.launch {
                try {
                    val jpeg = withContext(Dispatchers.IO) { runCatching { portraitJpeg(resolver, uri) }.getOrNull() }
                    if (jpeg == null) errorRes = R.string.profile_photo_invalid else draft.jpeg = jpeg
                } finally {
                    draft.loading = false
                }
            }
        }
    }
    val takePicture = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok ->
        val file = pendingCameraPath?.let(::File)
        pendingCameraPath = null
        if (file == null) return@rememberLauncherForActivityResult
        if (!ok) {
            file.delete()
            return@rememberLauncherForActivityResult
        }
        draft.loading = true
        errorRes = null
        scope.launch {
            try {
                val jpeg = withContext(Dispatchers.IO) {
                    runCatching { portraitJpeg(resolver, Uri.fromFile(file)) }.getOrNull()
                }
                if (jpeg == null) errorRes = R.string.profile_photo_invalid else draft.jpeg = jpeg
            } finally {
                file.delete()
                draft.loading = false
            }
        }
    }
    fun launchCamera() {
        val dir = File(context.cacheDir, "camera_photos").apply { mkdirs() }
        val file = runCatching { File.createTempFile("portrait_", ".jpg", dir) }.getOrNull()
        if (file == null) {
            errorRes = R.string.profile_photo_camera_unavailable
            return
        }
        val uri = runCatching {
            FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
        }.getOrNull()
        if (uri == null) {
            file.delete()
            errorRes = R.string.profile_photo_camera_unavailable
            return
        }
        pendingCameraPath = file.absolutePath
        try {
            takePicture.launch(uri)
        } catch (_: ActivityNotFoundException) {
            pendingCameraPath = null
            file.delete()
            errorRes = R.string.profile_photo_camera_unavailable
        }
    }
    val cameraPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) launchCamera() else errorRes = R.string.profile_photo_camera_denied
    }
    fun takePhoto() {
        errorRes = null
        if (ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            launchCamera()
        } else {
            cameraPermission.launch(Manifest.permission.CAMERA)
        }
    }
    fun pick() {
        errorRes = null
        picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
    }

    val shown = draft.jpeg ?: photo
    val removable = draft.jpeg != null || (photo != null && onRemove != null)
    val label = stringResource(if (shown != null) R.string.profile_photo_change else R.string.profile_photo_optional)
    val busy = draft.loading || saving
    Row(
        modifier = Modifier
            .clickable(enabled = !busy, role = Role.Button) {
                if (cameraAvailable || removable) choosing = true else pick()
            }
            .semantics(mergeDescendants = true) { contentDescription = label },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        // A form has no name yet: the circle holds the camera alone, with its label beside it.
        val empty = name.isEmpty() && shown == null
        Box(Modifier.size(60.dp)) {
            if (empty) {
                Box(Modifier.size(56.dp).clip(CircleShape).background(colors.surface).border(MbTokens.Size.hair, colors.line, CircleShape))
            } else {
                MbProfilePortrait(name, shown)
            }
            Box(
                modifier = Modifier
                    .align(if (empty) Alignment.Center else Alignment.BottomEnd)
                    .size(24.dp)
                    .clip(CircleShape)
                    .background(colors.main)
                    // The ring keeps the badge apart from the green header band (048).
                    .border(1.5.dp, colors.raised, CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                if (busy) {
                    MbSpinner(size = 14.dp, color = colors.onMain)
                } else {
                    Icon(painterResource(R.drawable.ic_camera), contentDescription = null, tint = colors.onMain, modifier = Modifier.size(14.dp))
                }
            }
        }
        if (name.isEmpty()) BasicText(label, style = LocalMbType.current.bodyStrong.copy(color = colors.mainText))
    }
    errorRes?.let {
        MbBanner(kind = MbBannerKind.Error, text = stringResource(it))
    }
    if (choosing) {
        MbBottomSheet(onDismiss = { choosing = false }, title = label) {
            Column(Modifier.padding(start = space.s4, end = space.s4, top = space.s2, bottom = space.s4)) {
                MbListCard {
                    if (cameraAvailable) {
                        MbListRow(
                            primary = stringResource(R.string.profile_photo_take),
                            icon = R.drawable.ic_camera,
                            showDivider = true,
                            onClick = { choosing = false; takePhoto() },
                        )
                    }
                    MbListRow(
                        primary = stringResource(R.string.profile_photo_choose),
                        icon = R.drawable.ic_image,
                        showDivider = removable,
                        onClick = { choosing = false; pick() },
                    )
                    if (removable) {
                        MbListRow(
                            primary = stringResource(R.string.profile_photo_remove),
                            icon = R.drawable.ic_trash_2,
                            danger = true,
                            showDivider = false,
                            onClick = {
                                choosing = false
                                errorRes = null
                                if (draft.jpeg != null) draft.jpeg = null else onRemove?.invoke()
                            },
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun MbProfilePhotoEditor(
    name: String,
    photo: String?,
    hasCamera: Boolean? = null,
    onSave: suspend (String?) -> Boolean,
) {
    val draft = remember { ProfilePhotoDraft() }
    val scope = rememberCoroutineScope()
    var saving by remember { mutableStateOf(false) }
    fun save(jpeg: String?) {
        saving = true
        scope.launch {
            try {
                if (onSave(jpeg)) draft.jpeg = null
            } finally {
                saving = false
            }
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s2)) {
        MbProfilePhotoPicker(draft, name, photo, saving, onRemove = { save(null) }, hasCamera = hasCamera)
        if (draft.jpeg != null) {
            MbButton(
                text = stringResource(R.string.profile_photo_save),
                variant = MbButtonVariant.Secondary,
                onClick = { save(draft.jpeg) },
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
