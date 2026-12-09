import java.util.ServiceLoader;
import javax.tools.JavaCompiler;
import javax.tools.ToolProvider;

public class JavacProviderProbe {
    public static void main(String[] args) {
        JavaCompiler tool = ToolProvider.getSystemJavaCompiler();
        System.out.println(tool.name());
        System.out.println(tool.getClass().getName());
        System.out.println(tool.getClass().getModule().getName());
        System.out.println(tool.getClass().getClassLoader() == ClassLoader.getSystemClassLoader());
        System.out.println(ServiceLoader.load(JavaCompiler.class, ClassLoader.getPlatformClassLoader()).findFirst().isPresent());
        ServiceLoader<JavaCompiler> loader = ServiceLoader.load(JavaCompiler.class, ClassLoader.getSystemClassLoader());
        JavaCompiler first = loader.findFirst().get();
        System.out.println(first.name());
        System.out.println(loader.iterator().next() == first);
        loader.reload();
        System.out.println(loader.iterator().next() != first);
        ServiceLoader<JavaCompiler> fromBoot = ServiceLoader.load(ModuleLayer.boot(), JavaCompiler.class);
        System.out.println(fromBoot.stream().iterator().next().type() == tool.getClass());
        System.out.println(fromBoot.findFirst().get().getClass() == tool.getClass());
        System.out.println(!ServiceLoader.load(ModuleLayer.empty(), JavaCompiler.class).findFirst().isPresent());
    }
}
