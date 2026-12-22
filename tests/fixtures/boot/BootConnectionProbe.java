import java.lang.reflect.Method;
import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Path;
import java.util.jar.JarFile;
import org.springframework.boot.loader.launch.LaunchedClassLoader;
import org.springframework.boot.loader.net.protocol.jar.JarUrlClassLoader;

public class BootConnectionProbe {
    static Method connect;
    static Method jarFile;

    static AutoCloseable acquire(JarUrlClassLoader loader, URL root) throws Exception {
        return (AutoCloseable) connect.invoke(loader, root);
    }

    static JarFile file(AutoCloseable connection) throws Exception {
        return (JarFile) jarFile.invoke(connection);
    }

    static JarFile cached(URL root) throws Exception {
        return ((JarURLConnection) root.openConnection()).getJarFile();
    }

    static void check(boolean ok, String description) {
        if (!ok) throw new AssertionError(description);
        System.out.println(description);
    }

    static boolean closed(JarFile jar) {
        try {
            jar.size();
            return false;
        } catch (IllegalStateException expected) {
            return true;
        }
    }

    public static void main(String[] args) throws Exception {
        URLClassLoader app = (URLClassLoader) BootConnectionProbe.class.getClassLoader();
        URL[] roots = app.getURLs();
        check(!roots[0].equals(roots[1]), "distinct URLs");
        for (URL root : roots) {
            JarURLConnection c = (JarURLConnection) root.openConnection();
            c.setUseCaches(false);
            try (JarFile jar = c.getJarFile()) {
                check(jar.size() > 0, "direct root");
            }
        }
        connect = JarUrlClassLoader.class.getDeclaredMethod("connect", URL.class);
        connect.setAccessible(true);
        jarFile = connect.getReturnType().getDeclaredMethod("jarFile");
        jarFile.setAccessible(true);
        JarUrlClassLoader first = new LaunchedClassLoader(false, roots, null);
        JarUrlClassLoader second = new LaunchedClassLoader(false, roots, null);
        AutoCloseable a = acquire(first, roots[0]);
        AutoCloseable b = acquire(first, new URL(roots[0], "/"));
        AutoCloseable other = acquire(first, roots[1]);
        AutoCloseable independent = acquire(second, roots[0]);
        check(a != null && file(a) != null, "first result");
        check(other != null && file(other) != null, "second result");
        check(a == b, "same URL");
        check(a != other, "different roots");
        check(a != independent, "different loaders");
        JarFile shared = file(a);
        JarFile idle = file(other);
        JarFile separate = file(independent);
        check(shared.size() > 0 && idle.size() > 0, "opened");
        a.close();
        other.close();
        independent.close();
        check(!closed(idle), "idle cached");
        URL local = new URL("jar:" + Path.of("nested.jar").toUri() + "!/");
        URL marker = new URL(roots[1], "marker.txt");
        JarFile external = cached(local);
        check(external == cached(local), "local jar cached");
        JarFile original = cached(roots[1]);
        check(original == cached(marker), "root and member share handler cache");
        check(original != idle, "loader and handler caches separate");
        first.clearCache();
        check(!closed(original), "caller retains file after handler clear");
        JarFile reopened = cached(local);
        check(external != reopened, "local jar cache invalidated");
        check(!closed(external), "original local jar remains open");
        external.close();
        check(reopened == cached(local), "late local close preserves replacement");
        JarFile replacement = cached(marker);
        check(original != replacement, "handler cache invalidated");
        original.close();
        check(replacement == cached(roots[1]), "late close preserves replacement");
        check(closed(idle), "idle released");
        check(!closed(shared), "borrow survives clear");
        check(!closed(separate), "other loader unaffected");
        b.close();
        check(closed(shared), "last borrow released");
        AutoCloseable fresh = acquire(first, roots[0]);
        check(a != fresh, "fresh connection");
        JarFile retained = file(fresh);
        first.close();
        check(!closed(retained), "borrow survives close");
        fresh.close();
        check(closed(retained), "released after close");
        second.close();
        check(closed(separate), "second loader released");
        check(replacement == cached(marker), "loader close preserves handler cache");
        replacement.close();
        reopened.close();
    }
}
