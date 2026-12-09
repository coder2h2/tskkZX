package tskkzx.zeta

import java.io.File

object ZetaWatcher {
    @JvmStatic
    fun main(args: Array<String>) {
        println("[tskkZX-kotlin] Warming GPU shader caches & tuning DRM clocks")
        val home = System.getProperty("user.home") ?: "/root"
        File("$home/.cache/mesa_shader_cache").mkdirs()
        File("$home/.nv/ComputeCache").mkdirs()

        File("/sys/class/drm").listFiles()?.forEach { card ->
            val dev = File(card, "device")
            val dpm = File(dev, "power_dpm_force_performance_level")
            if (dpm.exists()) {
                runCatching { dpm.writeText("high") }
            }
            val dpmState = File(dev, "power_dpm_state")
            if (dpmState.exists()) {
                runCatching { dpmState.writeText("performance") }
            }
            val sclkOd = File(dev, "pp_sclk_od")
            if (sclkOd.exists()) {
                runCatching { sclkOd.writeText("5") }
            }
        }
        println("[tskkZX-kotlin] Zeta GPU & shader optimization complete")
    }
}
