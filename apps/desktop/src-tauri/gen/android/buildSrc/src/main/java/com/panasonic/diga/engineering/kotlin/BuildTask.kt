import java.io.File
import java.nio.file.Files
import org.apache.tools.ant.taskdefs.condition.Os
import org.gradle.api.DefaultTask
import org.gradle.api.GradleException
import org.gradle.api.logging.LogLevel
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.TaskAction
import javax.inject.Inject
import org.gradle.process.ExecOperations

abstract class BuildTask : DefaultTask() {
    @get:Inject
    abstract val execOperations: ExecOperations

    @Input
    var rootDirRel: String? = null
    @Input
    var projectDir: String? = null
    @Input
    var target: String? = null
    @Input
    var release: Boolean? = null
    @Input
    var forceRustBuild: Boolean = false

    @TaskAction
    fun assemble() {
        val projDirPath = projectDir ?: throw GradleException("projectDir cannot be null")
        val projDir = File(projDirPath)
        val cliOptionsFile = File(projDir.parentFile, ".tauri/cli-options-server.json")
        if (cliOptionsFile.isFile) {
            runWithWindowsFallbacks("npm") { execName ->
                runTauriCli(execName)
            }
            return
        }

        val targetName = target ?: throw GradleException("target cannot be null")
        val abi = when (targetName) {
            "aarch64" -> "arm64-v8a"
            "armv7" -> "armeabi-v7a"
            "i686" -> "x86"
            "x86_64" -> "x86_64"
            else -> throw GradleException("Unsupported Rust Android target '$targetName' for standalone build")
        }
        val jniLibsDir = File(projDir, "src/main/jniLibs")
        val soPath = File(File(jniLibsDir, abi), "libpanadiga_lib.so").toPath()
        val hasPrebuiltSo = Files.exists(soPath) && Files.size(soPath) > 0L
        if (!forceRustBuild && hasPrebuiltSo) {
            logger.lifecycle(
                "Standalone Gradle build: reusing existing JNI library {} (no .tauri/cli-options-server.json; pass -Ppanadiga.forceRustBuild=true to rebuild via cargo-ndk).",
                soPath,
            )
            return
        }

        runWithWindowsFallbacks("cargo") { execName ->
            runCargoNdk(execName, projDir, abi, jniLibsDir)
        }
    }

    private fun runWithWindowsFallbacks(executable: String, runner: (String) -> Unit) {
        try {
            runner(executable)
        } catch (e: Exception) {
            if (Os.isFamily(Os.FAMILY_WINDOWS)) {
                val fallbacks = listOf(
                    "$executable.exe",
                    "$executable.cmd",
                    "$executable.bat",
                )
                var lastException: Exception = e
                for (fallback in fallbacks) {
                    try {
                        runner(fallback)
                        return
                    } catch (fallbackException: Exception) {
                        lastException = fallbackException
                    }
                }
                throw lastException
            } else {
                throw e
            }
        }
    }

    fun runCargoNdk(executable: String, projDir: File, abi: String, jniLibsDir: File) {
        val rootRel = rootDirRel ?: throw GradleException("rootDirRel cannot be null")
        val releaseMode = release ?: throw GradleException("release cannot be null")
        val args = mutableListOf(
            "ndk",
            "-t",
            abi,
            "-o",
            jniLibsDir.absolutePath,
            "build",
        )
        if (releaseMode) {
            args.add("--release")
        }

        execOperations.exec {
            workingDir(File(projDir, rootRel))
            executable(executable)
            args(args)
        }.assertNormalExitValue()
    }

    fun runTauriCli(executable: String) {
        val rootDirRel = rootDirRel ?: throw GradleException("rootDirRel cannot be null")
        val target = target ?: throw GradleException("target cannot be null")
        val release = release ?: throw GradleException("release cannot be null")
        val args = listOf("run", "--", "tauri", "android", "android-studio-script")

        execOperations.exec {
            workingDir(File(projectDir, rootDirRel))
            executable(executable)
            args(args)
            if (logger.isEnabled(LogLevel.DEBUG)) {
                args("-vv")
            } else if (logger.isEnabled(LogLevel.INFO)) {
                args("-v")
            }
            if (release) {
                args("--release")
            }
            args(listOf("--target", target))
        }.assertNormalExitValue()
    }
}