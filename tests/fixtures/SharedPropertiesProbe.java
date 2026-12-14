import java.io.IOException;
import java.io.InputStream;
import java.util.Properties;

public class SharedPropertiesProbe {
    private static void load(Properties target) throws IOException {
        target.load(SharedPropertiesProbe.class.getResourceAsStream("/settings.properties"));
    }

    private static final class Recording extends Properties {
        public void load(InputStream source) throws IOException {
            System.out.println("override=" + source.read());
        }
    }

    private static final class Observing extends Properties {
        public Object put(Object key, Object value) {
            if ("limit".equals(key)) {
                System.out.println(value + ":" + Thread.holdsLock(this));
            }
            return super.put(key, value);
        }
    }

    public static void main(String[] args) throws Exception {
        Properties defaults = new Properties();
        defaults.setProperty("other", "default");
        Properties target = new Properties(defaults);
        target.setProperty("limit", "old");
        target.setProperty("keep", "present");
        Properties alias = target;
        synchronized (alias) {
            load(target);
            System.out.println(Thread.holdsLock(alias));
        }
        System.out.println(Thread.holdsLock(alias));
        System.out.println(alias.getProperty("limit") + ":" + alias.getProperty("keep")
                + ":" + alias.getProperty("other") + ":" + alias.getProperty("label"));
        alias.setProperty("limit", "changed");
        load(target);
        System.out.println(alias.getProperty("limit"));
        load(new Recording());
        load(new Observing());
        try {
            load(null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}
