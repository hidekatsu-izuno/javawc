package test.assertions.launcher;

import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Paths;

public final class LayoutLauncher {
    public static void main(String[] args) throws Exception {
        URL classes = Paths.get(args[0]).toUri().toURL();
        try (URLClassLoader loader = new URLClassLoader(
                new URL[] {classes}, LayoutLauncher.class.getClassLoader())) {
            Class<?> main = loader.loadClass("test.assertions.app.LayoutApplication");
            main.getMethod("main", String[].class).invoke(null, (Object) new String[0]);
        }
    }
}
