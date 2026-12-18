import java.util.*;
import java.util.concurrent.*;

public class BundleInitProbe {
    public static class Words extends ListResourceBundle {
        protected Object[][] getContents() { return new Object[][]{{"k", "v"}}; }
    }
    static class Factory extends ResourceBundle.Control {
        final CountDownLatch ready = new CountDownLatch(2);
        final boolean cache;
        Factory(boolean cache) { this.cache = cache; }
        public List<String> getFormats(String name) { return FORMAT_CLASS; }
        public ResourceBundle newBundle(String name, Locale locale, String format,
                ClassLoader loader, boolean reload) {
            Words words = new Words();
            ready.countDown();
            try {
                if (!ready.await(10, TimeUnit.SECONDS)) throw new AssertionError("factory blocked");
            } catch (InterruptedException e) { throw new AssertionError(e); }
            return words;
        }
        public long getTimeToLive(String baseName, Locale locale) {
            return cache ? TTL_NO_EXPIRATION_CONTROL : TTL_DONT_CACHE;
        }
    }
    static ResourceBundle lookup(final Factory factory) {
        return ResourceBundle.getBundle("pending.words", Locale.ROOT, factory);
    }
    static void run(boolean cache) throws Exception {
        ResourceBundle.clearCache();
        final Factory f = new Factory(cache);
        final ResourceBundle[] found = new ResourceBundle[2];
        Thread first = new Thread(() -> found[0] = lookup(f));
        Thread second = new Thread(() -> found[1] = lookup(f));
        first.start();
        second.start();
        first.join();
        second.join();
        System.out.println(found[0].getString("k") + found[1].getString("k"));
        System.out.println(found[0] == found[1]);
        System.out.println(found[0] == lookup(f));
    }
    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.ROOT);
        run(true);
        run(false);
        // A nested lookup can publish the very same key before the
        // outer factory returns, even on a single Java thread.
        ResourceBundle.clearCache();
        final ResourceBundle[] inner = new ResourceBundle[1];
        ResourceBundle.Control f = new ResourceBundle.Control() {
            public ResourceBundle newBundle(String name, Locale locale, String format,
                    ClassLoader loader, boolean reload) {
                if (inner[0] == null)
                    inner[0] = ResourceBundle.getBundle(name, locale);
                return new Words();
            }
        };
        String name = "BundleInitProbe$Words";
        ResourceBundle outer = ResourceBundle.getBundle(name, Locale.ROOT, f);
        System.out.println(outer == inner[0]);
        System.out.println(outer == ResourceBundle.getBundle(name, Locale.ROOT));
    }
}
