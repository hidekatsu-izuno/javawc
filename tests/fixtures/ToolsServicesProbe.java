import java.io.File;
import java.net.URLClassLoader;
import java.util.Arrays;
import javax.tools.*;
import static javax.tools.StandardLocation.*;

public class ToolsServicesProbe {
    public static void main(String[] args) throws Exception {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        try (StandardJavaFileManager manager = compiler.getStandardFileManager(null, null, null)) {
            System.out.println(manager.getClassLoader(StandardLocation.locationFor("UNSET")) == null);
            manager.setLocation(ANNOTATION_PROCESSOR_PATH,
                    Arrays.asList(new File(args[0], "empty"), new File(args[0], "plugin.jar")));
            JavaFileManager wrapper = new ForwardingJavaFileManager<>(manager) {};
            try (URLClassLoader loader = (URLClassLoader) wrapper.getClassLoader(ANNOTATION_PROCESSOR_PATH)) {
                System.out.println(loader.getURLs().length);
                System.out.println(loader.getResource("META-INF/services/java.lang.Runnable") != null);
            }
            for (Runnable task : wrapper.getServiceLoader(ANNOTATION_PROCESSOR_PATH, Runnable.class)) {
                task.run();
            }
            try {
                manager.getClassLoader(MODULE_PATH);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println("module path rejected");
            }
            try {
                manager.getServiceLoader(CLASS_PATH, null);
                throw new AssertionError();
            } catch (NullPointerException expected) {
                System.out.println("null rejected");
            }
        }
    }
}
