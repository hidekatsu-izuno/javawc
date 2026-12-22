import java.nio.file.Path;
import java.util.List;
import java.util.ServiceConfigurationError;
import java.util.ServiceLoader;
import java.util.spi.ResourceBundleProvider;
import javax.tools.*;

public class ToolsServiceFactoryProbe {
    public static void main(String[] args) throws Exception {
        try (var manager = ToolProvider.getSystemJavaCompiler().getStandardFileManager(null, null, null)) {
            for (String mode : List.of("factory", "automatic", "null", "throw")) {
                System.out.println(mode);
                manager.setLocationFromPaths(StandardLocation.MODULE_PATH, List.of(Path.of(args[0], mode)));
                var loader = manager.getServiceLoader(StandardLocation.MODULE_PATH, ResourceBundleProvider.class);
                var descriptor = loader.stream().findFirst().get();
                System.out.println("type " + descriptor.type().getName());
                try {
                    var first = descriptor.get();
                    if (mode.equals("null") || mode.equals("throw")) throw new AssertionError(mode);
                    System.out.println(first.getClass().getName());
                    System.out.println(first != descriptor.get());
                    var cached = loader.iterator().next();
                    System.out.println(cached == loader.iterator().next());
                    loader.reload();
                    System.out.println(cached != loader.iterator().next());
                } catch (ServiceConfigurationError e) {
                    if (!mode.equals("null") && !mode.equals("throw")) throw e;
                    System.out.println(e.getMessage());
                    System.out.println(e.getCause() == null ? "no cause" : e.getCause().getClass().getName());
                }
            }
        }
    }
}
