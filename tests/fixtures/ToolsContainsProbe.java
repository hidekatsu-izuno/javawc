import javax.tools.*;
import static javax.tools.StandardLocation.SYSTEM_MODULES;

public class ToolsContainsProbe {
    public static void main(String[] args) throws Exception {
        var compiler = ToolProvider.getSystemJavaCompiler();
        try (var manager = compiler.getStandardFileManager(null, null, null)) {
            JavaFileManager wrapper = new ForwardingJavaFileManager<>(manager) {};
            var base = wrapper.getLocationForModule(SYSTEM_MODULES, "java.base");
            var file = wrapper.getJavaFileForInput(base, "java.lang.String", JavaFileObject.Kind.CLASS);
            System.out.println(wrapper.contains(SYSTEM_MODULES, file));
            System.out.println(wrapper.contains(base, file));
            try {
                wrapper.contains(SYSTEM_MODULES, new ForwardingJavaFileObject<>(file) {});
                throw new AssertionError("foreign file accepted");
            } catch (IllegalArgumentException expected) {
                System.out.println("foreign file");
            }
            try {
                wrapper.contains(SYSTEM_MODULES, null);
                throw new AssertionError("null accepted");
            } catch (NullPointerException expected) {
                System.out.println("null file");
            }
        }
    }
}
