import java.io.File;
import java.io.StringWriter;
import java.nio.file.Files;
import java.util.Arrays;
import javax.tools.*;

public class ToolsLevelsProbe {
    static final JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();

    static void compile(File root, String name, String... options) throws Exception {
        File input = new File(root, name + ".java");
        File output = new File(root, name + ".class");
        boolean created = false;
        try (StandardJavaFileManager fm = compiler.getStandardFileManager(null, null, null)) {
            var sources = fm.getJavaFileObjects(input);
            var task = compiler.getTask(new StringWriter(), fm, null, Arrays.asList(options), null, sources);
            created = true;
            if (!task.call()) {
                System.out.println(name + " rejected");
                return;
            }
            byte[] data = Files.readAllBytes(output.toPath());
            System.out.println(name + " " + (data[7] & 255));
        } catch (IllegalArgumentException error) {
            if (created) throw error;
            System.out.println(name + " invalid options");
        } catch (IllegalStateException error) {
            if (!created) throw error;
            System.out.println(name + " invalid task");
        }
    }

    public static void main(String[] args) throws Exception {
        File root = new File(args[0]);
        for (String flag : new String[]{"-source", "-target", "--source", "--target", "--target=17",
                "--source=11", "-source=8", "--targeted"}) {
            System.out.println(flag + " " + compiler.isSupportedOption(flag));
        }
        compile(root, "Legacy", "-source", "1.8", "-target", "1.8");
        compile(root, "Mixed", "--source=11", "--target", "17");
        compile(root, "DefaultTarget", "-source", "17");
        compile(root, "Conflict", "--release", "17", "-source", "17");
        compile(root, "TooOld", "--source", "17", "--target=11");
        compile(root, "TextBlock", "--source", "11", "--target", "21");
        compile(root, "TextBlock", "--source", "17", "--target", "21");
        System.out.println(compiler.run(null, null, null, "-source", "17", "-target", "21",
                new File(root, "Command.java").getPath()));
        System.out.println(Files.readAllBytes(new File(root, "Command.class").toPath())[7]);
    }
}
