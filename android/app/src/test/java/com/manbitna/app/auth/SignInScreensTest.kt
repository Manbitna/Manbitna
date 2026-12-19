package com.manbitna.app.auth

import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density as ResourceDensity
import com.manbitna.api.CodeRequestAccepted
import com.manbitna.api.Problem
import com.manbitna.api.ProblemException
import com.manbitna.api.SessionResponse
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.junit.Rule
import org.junit.Test

/** 017 FR-003: sign-in steps at 390 dp, Arabic, light, side by side with iOS `SignInView`. Fictional data. */
class SignInScreensTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(
            locale = "ar", softButtons = false, screenWidth = 1170, screenHeight = 2532,
            density = ResourceDensity.XXHIGH, xdpi = 480, ydpi = 480,
        ),
        maxPercentDifference = 1.5,
    )

    private class Api(private val offline: Boolean = false) : StubManbitnaApi() {
        override suspend fun requestCode(email: String): CodeRequestAccepted =
            if (offline) throw java.net.UnknownHostException() else CodeRequestAccepted(60)
        override suspend fun verifyCode(email: String, code: String, deviceLabel: String): SessionResponse =
            throw ProblemException(Problem(title = "الرمز غير صحيح. أعد إدخاله.", status = 400, code = "code_invalid", attemptsLeft = 4))
    }

    private fun model(offline: Boolean = false) =
        SignInViewModel(Api(offline), InMemorySessionStore(), CoroutineScope(Dispatchers.Unconfined), deviceLabel = "Pixel 8")

    private fun snap(name: String, vm: SignInViewModel) =
        paparazzi.snapshot(name = name) { MbTheme(appearance = MbAppearance.Light, reducedMotion = true) { SignInFlow(vm) } }

    @Test fun email() = snap("signin_email_390_ar_light", model())

    @Test fun emailError() = snap(
        "signin_email_error_390_ar_light",
        model(offline = true).apply { setEmail("amina@sidr.example"); requestCode() },
    )

    @Test fun code() = snap("signin_code_390_ar_light", model().apply { setEmail("amina@sidr.example"); requestCode() })

    @Test fun codeError() = snap(
        "signin_code_error_390_ar_light",
        model().apply { setEmail("amina@sidr.example"); requestCode(); setCode("123456"); verifyCode() },
    )
}
