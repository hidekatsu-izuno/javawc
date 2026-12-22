import javax.tools.JavaCompiler;
import javax.tools.ToolProvider;

// Launched in source-file mode from a private build directory. The toolchain
// and the processors run on the build host, never in the deployed module.
class ProjectCompiler {
    public static void main(String[] args) {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        if (compiler == null) {
            System.err.println("A JDK with javax.tools.JavaCompiler is required");
            System.exit(1);
        }
        System.exit(compiler.run(null, System.out, System.err, args));
    }
}
