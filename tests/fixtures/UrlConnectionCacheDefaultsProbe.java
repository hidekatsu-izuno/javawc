import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLConnection;
import java.net.URLStreamHandler;
import java.util.Locale;

public final class UrlConnectionCacheDefaultsProbe {
    private static final class Connection extends URLConnection {
        Connection(URL url) {
            super(url);
        }

        public void connect() {}

        boolean inheritedUseCaches() {
            return useCaches;
        }
    }

    private static void values(URLConnection... connections) {
        StringBuilder line = new StringBuilder();
        for (URLConnection connection : connections) {
            if (line.length() != 0) {
                line.append('|');
            }
            line.append(connection.getUseCaches()).append('/');
            line.append(connection.getDefaultUseCaches());
        }
        System.out.println(line);
    }

    private static void nullProtocol(Method method, Object... arguments) throws Exception {
        try {
            method.invoke(null, arguments);
        } catch (InvocationTargetException failure) {
            Throwable cause = failure.getCause();
            System.out.println(cause.getClass().getName() + "|" + cause.getMessage());
        }
    }

    private static void jarCache(URL url) throws Exception {
        JarURLConnection first = (JarURLConnection) url.openConnection();
        JarURLConnection second = (JarURLConnection) url.openConnection();
        System.out.println(first.getJarFile() == second.getJarFile());
    }

    public static void main(String[] args) throws Exception {
        URL file = new URL("file:/javawc-cache-defaults");
        URL http = new URL("http://localhost:18080/cache-defaults");
        URL jar = UrlConnectionCacheDefaultsProbe.class.getResource("UrlConnectionCacheDefaultsProbe.class");
        URL custom = new URL("cache-test", "localhost", -1, "/test", new URLStreamHandler() {
            protected URLConnection openConnection(URL url) {
                return new Connection(url);
            }
        });
        URLConnection old = file.openConnection();
        Connection withoutUrl = new Connection(null);
        values(old, http.openConnection(), jar.openConnection(), custom.openConnection(), withoutUrl);
        jarCache(jar);
        old.setDefaultUseCaches(false);
        values(old, file.openConnection(), http.openConnection(), jar.openConnection(),
                custom.openConnection(), withoutUrl, new Connection(null));
        jarCache(jar);
        withoutUrl.setUseCaches(false);
        values(withoutUrl, old);
        System.out.println(withoutUrl.inheritedUseCaches() == withoutUrl.getUseCaches());

        Method get;
        Method set;
        try {
            get = URLConnection.class.getMethod("getDefaultUseCaches", String.class);
            set = URLConnection.class.getMethod("setDefaultUseCaches", String.class, boolean.class);
        } catch (NoSuchMethodException unavailable) {
            System.out.println("protocol defaults unavailable");
            return;
        }
        set.invoke(null, "FiLe", true);
        set.invoke(null, "HTTP", true);
        set.invoke(null, "CACHE-test", true);
        URLConnection oldJar = jar.openConnection();
        values(old, file.openConnection(), http.openConnection(), oldJar, custom.openConnection());
        System.out.println(get.invoke(null, "file") + "|" + get.invoke(null, "hTtP") + "|"
                + get.invoke(null, "jAr") + "|" + get.invoke(null, "other"));
        set.invoke(null, "JAR", true);
        set.invoke(null, "cache-TEST", false);
        withoutUrl.setDefaultUseCaches(true);
        values(oldJar, jar.openConnection(), custom.openConnection(), new Connection(null));
        set.invoke(null, "file", false);
        set.invoke(null, "hTtp", false);
        values(file.openConnection(), http.openConnection(), jar.openConnection(), old);
        jarCache(jar);
        System.out.println(get.invoke(null, "FILE") + "|" + get.invoke(null, "http") + "|"
                + get.invoke(null, "JAR") + "|" + get.invoke(null, "other"));
        Locale original = Locale.getDefault();
        try {
            Locale.setDefault(new Locale("tr", "TR"));
            set.invoke(null, "I", false);
            set.invoke(null, "\u0130", false);
            System.out.println(get.invoke(null, "i") + "|" + get.invoke(null, "i\u0307") + "|"
                    + get.invoke(null, "\u0131") + "|" + get.invoke(null, ""));
        } finally {
            Locale.setDefault(original);
        }
        nullProtocol(get, (Object) null);
        nullProtocol(set, null, false);
    }
}
