import java.io.ByteArrayOutputStream;
import javax.lang.model.SourceVersion;
import javax.tools.JavaCompiler;
import javax.tools.ToolProvider;

public class JavaCompilerRunProbe {
    public static void main(String[] args) {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        System.out.println(compiler.getSourceVersions().contains(SourceVersion.RELEASE_3));
        System.out.println(compiler.getSourceVersions().contains(SourceVersion.latest()));
        System.out.println(compiler.isSupportedOption("-proc:none"));
        System.out.println(compiler.isSupportedOption("--release"));
        System.out.println(compiler.isSupportedOption("--missing-option"));

        ByteArrayOutputStream errors = new ByteArrayOutputStream();
        System.out.println(compiler.run(null, null, errors, "-proc:none", "-d", "generated",
                "-classpath", "helper.jar", "src/Calc.java"));
        System.out.println(errors.size() == 0);
        System.out.println(compiler.run(null, null, errors, "src/Standalone.java"));
        System.out.println(errors.size() == 0);
        if (compiler.isSupportedOption("--release") == 1) {
            System.out.println(compiler.run(null, null, errors, "--release=11",
                    "-d", "generated-11", "src/Standalone.java"));
            System.out.println(errors.size() == 0);
        }
        System.out.println(compiler.run(null, null, errors, "-d", "generated", "src/Broken.java"));
        System.out.println(errors.size() > 0);
        errors.reset();
        System.out.println(compiler.run(null, null, errors, "src/Missing.java"));
        System.out.println(errors.size() > 0);

        try {
            compiler.run(null, null, errors, "src/Standalone.java", null);
            System.out.println(false);
        } catch (NullPointerException expected) {
            System.out.println(true);
        }
    }
}
