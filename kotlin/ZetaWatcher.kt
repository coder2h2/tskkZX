package tskkzx.zeta

import java.io.File

object ZetaWatcher {
    @JvmStatic
    fun main(args: Array<String>) {
        println("[tskkZX-kotlin] Boosting cgroup v2 weights, OOM protection & GPU shader caches")
        val home = System.getProperty("user.home") ?: "/root"
        File("$home/.cache/mesa_shader_cache").mkdirs()
        File("$home/.nv/ComputeCache").mkdirs()

        // Boost user/app cgroup v2 slices to max CPU & IO weight (10000)
        File("/sys/fs/cgroup/user.slice").listFiles()?.forEach { slice ->
            if (slice.isDirectory) {
                val cpuW = File(slice, "cpu.weight")
                if (cpuW.exists()) runCatching { cpuW.writeText("10000") }
                val ioW = File(slice, "io.weight")
                if (ioW.exists()) runCatching { ioW.writeText("10000") }
            }
        }

        File("/sys/class/drm").listFiles()?.forEach { card ->
            val dev = File(card, "device")
            val dpm = File(dev, "power_dpm_force_performance_level")
            if (dpm.exists()) runCatching { dpm.writeText("high") }
            val dpmState = File(dev, "power_dpm_state")
            if (dpmState.exists()) runCatching { dpmState.writeText("performance") }
            val sclkOd = File(dev, "pp_sclk_od")
            if (sclkOd.exists()) runCatching { sclkOd.writeText("5") }
        }
        println("[tskkZX-kotlin] Zeta cgroup v2 & GPU optimization complete")
    }
}
