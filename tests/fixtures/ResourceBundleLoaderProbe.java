import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ListResourceBundle;
import java.util.Locale;
import java.util.MissingResourceException;
import java.util.ResourceBundle;

public final class ResourceBundleLoaderProbe {
    public static final class French extends ListResourceBundle {
        @Override
        protected Object[][] getContents() {
            return new Object[][] {{"locale", "fr"}};
        }
    }

    public static final class BuiltinBundle extends ListResourceBundle {
        @Override
        protected Object[][] getContents() {
            return new Object[][] {{"name", "application"}};
        }
    }

    private static final class MemoryLoader extends ClassLoader {
        private final String root;
        private int streams;
        private int closed;
        private int urls;
        private int lookups;

        MemoryLoader(String root) {
            super(null);
            this.root = root;
        }

        @Override
        public URL getResource(String name) {
            String resource;
            if (name.equals("fixtures/Messages.properties")) {
                resource = "/fixtures/" + root + ".properties";
            } else if (name.equals("fixtures/Messages_en.properties")) {
                resource = "/fixtures/english.properties";
            } else {
                return null;
            }
            urls++;
            return ResourceBundleLoaderProbe.class.getResource(resource);
        }

        @Override
        public Class<?> loadClass(String name) throws ClassNotFoundException {
            if (name.startsWith("fixtures.Messages")) lookups++;
            if (name.equals("fixtures.Messages_fr")) {
                return French.class;
            }
            return super.loadClass(name);
        }

        @Override
        public InputStream getResourceAsStream(String name) {
            byte[] data;
            if (name.equals("fixtures/Messages.properties")) {
                data = ("base=" + root + "\n").getBytes(StandardCharsets.UTF_8);
            } else if (name.equals("fixtures/Messages_en.properties")) {
                data = "locale=en\n".getBytes(StandardCharsets.UTF_8);
            } else {
                return null;
            }
            streams++;
            return new ByteArrayInputStream(data) {
                @Override
                public void close() {
                    closed++;
                }
            };
        }
    }

    public static void main(String[] args) {
        Locale original = Locale.getDefault();
        Locale.setDefault(Locale.US);
        try {
            ClassLoader application = ResourceBundleLoaderProbe.class.getClassLoader();
            String name = "ResourceBundleLoaderProbe$BuiltinBundle";
            ResourceBundle implicit = ResourceBundle.getBundle(name, Locale.ROOT);
            ResourceBundle explicit = ResourceBundle.getBundle(name, Locale.ROOT, application);
            System.out.println("application " + explicit.getString("name") + " " + (implicit == explicit));

            MemoryLoader first = new MemoryLoader("one");
            MemoryLoader second = new MemoryLoader("two");
            String base = "fixtures.Messages";
            ResourceBundle french = ResourceBundle.getBundle(base, Locale.FRANCE, first);
            System.out.println("class " + french.getString("locale") + " " + french.getString("base")
                    + " " + french.getBaseBundleName() + " " + french.getLocale());
            ResourceBundle german = ResourceBundle.getBundle(base, Locale.GERMANY, first);
            System.out.println("fallback " + german.getString("locale") + " " + german.getString("base")
                    + " " + german.getLocale());
            ResourceBundle other = ResourceBundle.getBundle(base, Locale.FRANCE, second);
            System.out.println("isolation " + other.getString("base") + " " + (french != other));
            System.out.println("cache " + (french == ResourceBundle.getBundle(base, Locale.FRANCE, first))
                    + " " + first.streams + " " + first.closed + " " + first.urls
                    + " " + second.streams + " " + second.closed + " " + second.urls);
            try {
                ResourceBundle.getBundle(name, Locale.ROOT, first);
                throw new AssertionError("private loader exposed an archive class");
            } catch (MissingResourceException expected) {
                System.out.println("missing " + expected.getClassName() + " " + expected.getKey());
            }
            try {
                ResourceBundle.getBundle(base, Locale.ROOT, (ClassLoader) null);
                throw new AssertionError("null loader");
            } catch (NullPointerException expected) {
                System.out.println("null loader");
            }
            int lookups = first.lookups;
            ResourceBundle.getBundle(base, Locale.FRANCE, first);
            System.out.println("cached misses " + (first.lookups - lookups));
            ResourceBundle.clearCache(first);
            ResourceBundle fresh = ResourceBundle.getBundle(base, Locale.FRANCE, first);
            System.out.println("clear first " + (fresh != french) + " " + fresh.getString("base")
                    + " " + (other == ResourceBundle.getBundle(base, Locale.FRANCE, second))
                    + " " + (implicit == ResourceBundle.getBundle(name, Locale.ROOT)));
            ResourceBundle.clearCache(application);
            ResourceBundle after = ResourceBundle.getBundle(name, Locale.ROOT);
            System.out.println("clear app " + (after != implicit)
                    + " " + (after == ResourceBundle.getBundle(name, Locale.ROOT, application))
                    + " " + (fresh == ResourceBundle.getBundle(base, Locale.FRANCE, first)));
            ResourceBundle.clearCache();
            System.out.println("clear caller " + (after != ResourceBundle.getBundle(name, Locale.ROOT))
                    + " " + (fresh == ResourceBundle.getBundle(base, Locale.FRANCE, first))
                    + " " + (other == ResourceBundle.getBundle(base, Locale.FRANCE, second)));
            try {
                ResourceBundle.clearCache(null);
                throw new AssertionError("clear null");
            } catch (NullPointerException expected) {
                System.out.println("clear null");
            }
        } finally {
            Locale.setDefault(original);
        }
    }
}
