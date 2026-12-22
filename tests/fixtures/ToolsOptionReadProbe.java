import java.nio.file.Path;
import java.util.List;
import javax.tools.*;
import static javax.tools.StandardLocation.*;

public class ToolsOptionReadProbe {
    public static void main(String[] args) throws Exception {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        for (String release : List.of("base", "8", "11", "16", "17", "25", "runtime")) {
            try (var fm = compiler.getStandardFileManager(null, null, null)) {
                fm.setPathFactory((first, more) -> Path.of(args[0], first));
                fm.handleOption("-encoding", List.of("ISO-8859-1").iterator());
                fm.handleOption("--multi-release", List.of(release).iterator());
                fm.handleOption("-cp", List.of("data.jar").iterator());
                fm.handleOption("--source-path=src", List.<String>of().iterator());
                var source = fm.getJavaFileForInput(SOURCE_PATH, "Demo", JavaFileObject.Kind.SOURCE);
                System.out.println(source.getCharContent(false));
                try {
                    var data = fm.getFileForInput(CLASS_PATH, "", "data.txt");
                    System.out.println(data.getCharContent(false));
                } catch (IllegalArgumentException invalid) {
                    if (!release.equals("base")) throw invalid;
                    System.out.println("invalid multi-release version");
                }
            }
        }
    }
}
