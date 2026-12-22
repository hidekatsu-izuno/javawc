import java.io.File;
import java.nio.file.Path;
import java.util.List;
import javax.tools.*;
import static javax.tools.StandardLocation.*;

public class ToolsOptionsProbe {
    static void show(StandardJavaFileManager manager, StandardLocation location) {
        System.out.println(location.getName());
        for (Path path : manager.getLocationAsPaths(location)) System.out.println(path);
    }

    public static void main(String[] args) throws Exception {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        try (var manager = compiler.getStandardFileManager(null, null, null)) {
            JavaFileManager wrapper = new ForwardingJavaFileManager<>(manager) {};
            manager.setPathFactory((first, more) -> Path.of("redirect", first));
            for (String flag : List.of("-cp", "-classpath", "--class-path", "--class-path=foo",
                    "--module-path", "-processorpath", "-s", "-h", "-d", "-g", "--unknown")) {
                System.out.println(flag + "=" + wrapper.isSupportedOption(flag));
            }
            System.out.println(wrapper.handleOption("-encoding", List.of("UTF-8").iterator()));
            System.out.println(wrapper.handleOption("--multi-release", List.of("17").iterator()));
            var paths = List.of(String.join(File.pathSeparator, "one", "two", "one"), "unused").iterator();
            System.out.println(wrapper.handleOption("-cp", paths));
            show(manager, CLASS_PATH);
            System.out.println(wrapper.handleOption("--source-path=src", paths));
            show(manager, SOURCE_PATH);
            System.out.println(wrapper.handleOption("--unknown", paths));
            System.out.println(paths.next());
            System.out.println(wrapper.handleOption("-d", List.of("missing-output").iterator()));
            show(manager, CLASS_OUTPUT);
            System.out.println(wrapper.handleOption("--processor-path=plugins", paths));
            show(manager, ANNOTATION_PROCESSOR_PATH);
            try {
                wrapper.handleOption("-s", paths);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println("missing argument");
            }
        }
    }
}
