import java.io.InputStream;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.net.URL;
import java.util.Enumeration;

public class BootProbe extends Choice {
    @Override
    public String source() { return "app"; }

    public static String missing(RuntimeException error) {
        return error.getMessage() + "-missing";
    }

    private static MethodHandle selectSource(MethodHandle app, MethodHandle dependency) {
        return MethodHandles.guardWithTest(MethodHandles.identity(boolean.class),
                MethodHandles.dropArguments(app, 0, boolean.class),
                MethodHandles.dropArguments(dependency, 0, boolean.class));
    }

    public static void main(String[] args) throws Throwable {
        ClassLoader app = BootProbe.class.getClassLoader();
        ClassLoader system = ClassLoader.getSystemClassLoader();
        String root = system.getResource("BOOT-INF/lib/README") == null ? "WEB-INF/" : "BOOT-INF/";
        System.out.println("urls " + (app instanceof java.net.URLClassLoader));
        if (app instanceof java.net.URLClassLoader urlsLoader) {
            for (URL entry : urlsLoader.getURLs()) {
                String address = entry.toExternalForm();
                System.out.println("cp " + entry.getProtocol() + " "
                        + address.substring(address.lastIndexOf(root)));
            }
        }
        for (String file : new String[] {"README", "broken.jar"}) {
            try (InputStream input = system.getResourceAsStream(root + "lib/" + file)) {
                System.out.println("outer " + file + " " + input.read());
            }
        }
        System.out.println("external " + ExternalBridge.origin() + "/"
                + (ExternalBridge.class.getClassLoader() == system));
        for (ClassLoader loader : new ClassLoader[] {system, app}) {
            Enumeration<URL> ordered = loader.getResources("order.txt");
            while (ordered.hasMoreElements()) {
                try (InputStream input = ordered.nextElement().openStream()) {
                    System.out.println((loader == system ? "parent " : "child ") + input.read());
                }
            }
        }
        System.out.println("context " + (Thread.currentThread().getContextClassLoader() == app));
        System.out.println("parent " + (app.getParent() == system) + "/" + (app == system));
        System.out.println("bridge " + ParentBridge.origin() + "/"
                + (ParentBridge.class.getClassLoader() == system) + "/"
                + (app.loadClass("ParentBridge") == system.loadClass("ParentBridge")));
        System.out.println("launcher " + (app.loadClass("org.springframework.boot.loader.launch.Launcher").getClassLoader() == system));
        System.out.println("parent array " + (ParentBridge[].class.getClassLoader() == system));
        System.out.println("modules " + (ParentBridge.class.getModule() == system.getUnnamedModule())
                + "/" + (ParentBridge.class.getModule() == BootProbe.class.getModule()));
        System.out.println("parent link " + ParentBridge.linkChild());
        System.out.println("parent lookup " + ParentBridge.sees("Choice") + "/" + ParentBridge.sees("ParentBridge"));
        try {
            System.out.println(ParentBridge.packageOnly());
        } catch (IllegalAccessError expected) {
            System.out.println("separate packages");
        }
        System.out.println("dependency " + Choice.value() + "/" + (Choice.class.getClassLoader() == app));
        BootProbe receiver = new BootProbe();
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodType type = MethodType.methodType(String.class);
        MethodHandle parent = lookup.findSpecial(Choice.class, "source", type, BootProbe.class);
        MethodHandle bound = lookup.bind(receiver, "source", type);
        System.out.println("dispatch " + (String) parent.invokeExact(receiver) + "/" + (String) bound.invokeExact());
        MethodHandle select = selectSource(bound, parent.bindTo(receiver));
        System.out.println("selected " + (String) select.invokeExact(app.getResource("choice.txt") != null)
                + "/" + (String) select.invokeExact(system.getResource("choice.txt") != null));
        MethodHandle decorate = lookup.findStatic(Choice.class, "decorate",
                MethodType.methodType(String.class, String.class));
        MethodHandle formatted = MethodHandles.filterReturnValue(select, decorate);
        System.out.println("decorated " + (String) formatted.invokeExact(true)
                + "/" + (String) formatted.invokeExact(false));
        MethodHandle require = lookup.findStatic(Choice.class, "require",
                MethodType.methodType(String.class, URL.class));
        MethodHandle missing = lookup.findStatic(BootProbe.class, "missing",
                MethodType.methodType(String.class, RuntimeException.class));
        MethodHandle checked = MethodHandles.catchException(require, Choice.Missing.class, missing);
        System.out.println("checked " + (String) checked.invokeExact(app.getResource("choice.txt"))
                + "/" + (String) checked.invokeExact(system.getResource("choice.txt")));
        System.out.println("system " + (system.getResource("choice.txt") != null));
        System.out.println("system directory " + (system.getResource("scanned/pkg/") != null));
        Enumeration<URL> packages = app.getResources("scanned/pkg/");
        while (packages.hasMoreElements()) {
            URL directory = packages.nextElement();
            System.out.println("directory " + directory.getProtocol() + " "
                    + directory.toExternalForm().endsWith("/scanned/pkg/"));
        }
        Enumeration<URL> urls = app.getResources("choice.txt");
        while (urls.hasMoreElements()) {
            URL entry = urls.nextElement();
            System.out.println("entry " + entry.getProtocol() + " " + entry.toExternalForm().contains("!/choice.txt"));
            if (entry.openConnection() instanceof java.net.JarURLConnection jar) {
                System.out.println("jar " + jar.getJarFileURL().getProtocol() + " " + jar.getEntryName());
                var file = jar.getJarFile();
                try (InputStream input = file.getInputStream(file.getJarEntry("choice.txt"))) {
                    System.out.println("member " + input.read());
                }
            }
            URL relative = new URL(entry, "./choice.txt");
            try (InputStream input = relative.openStream()) {
                System.out.println("relative " + entry.sameFile(relative) + " " + input.read());
            }
            try (InputStream input = entry.openStream()) {
                System.out.println("resource " + input.read());
            }
        }
        try {
            system.loadClass("Choice");
            System.out.println("system loaded dependency");
        } catch (ClassNotFoundException expected) {
            System.out.println("isolated");
        }
        System.out.println("app " + (app.loadClass("Choice") == Choice.class));
    }
}
