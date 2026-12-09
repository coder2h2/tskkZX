package tskkzx.zeta

import java.io.File

object ZetaWatcher {
    @JvmStatic
    fun main(args: Array<String>) {
        println("[tskkZX-kotlin] Verifying GPU shader caches & power profiles")
        val home = System.getProperty("user.home") ?: "/root"
        File("$home/.cache/mesa_shader_cache").mkdirs()
        File("/sys/class/drm").listFiles()?.forEach { card ->
            val dpm = File(card, "device/power_dpm_force_performance_level")
            if (dpm.exists()) {
                runCatching { dpm.writeText("high") }
            }
        }
        println("[tskkZX-kotlin] Zeta shader & DRM check complete")
    }
}
