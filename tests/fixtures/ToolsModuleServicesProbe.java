import java.nio.file.Path;
import java.util.List;
import java.util.ServiceLoader;
import java.util.spi.ResourceBundleProvider;
import javax.tools.*;
import static javax.tools.StandardLocation.*;

public class ToolsModuleServicesProbe {
    public static void main(String[] args) throws Exception {
        var compiler = ToolProvider.getSystemJavaCompiler();
        var root = Path.of(args[0]);
        try (var manager = compiler.getStandardFileManager(null, null, null)) {
            JavaFileManager wrapper = new ForwardingJavaFileManager<>(manager) {};
            for (String mode : List.of("explicit", "exploded", "automatic", "empty")) {
                var location = mode.equals("exploded") ? ANNOTATION_PROCESSOR_MODULE_PATH : MODULE_PATH;
                manager.setLocationFromPaths(location, List.of(root.resolve(mode)));
                ServiceLoader<ResourceBundleProvider> loader =
                        wrapper.getServiceLoader(location, ResourceBundleProvider.class);
                System.out.println(mode);
                if (!mode.equals("empty"))
                    System.out.println(loader.stream().findFirst().get().type().getName());
                for (int i = 0; i < 2; i++) {
                    int count = 0;
                    for (ResourceBundleProvider provider : loader) {
                        System.out.println(provider.getClass().getName());
                        provider.getBundle("test", null);
                        count++;
                    }
                    if (count != (mode.equals("empty") ? 0 : 1)) throw new AssertionError(mode);
                    loader.reload();
                }
            }
            manager.setLocationFromPaths(MODULE_PATH, List.of(root.resolve("missing")));
            try {
                wrapper.getServiceLoader(MODULE_PATH, ResourceBundleProvider.class);
                throw new AssertionError("unresolved dependency");
            } catch (java.lang.module.FindException expected) {
                System.out.println("missing module rejected");
            }
        }
    }
}
