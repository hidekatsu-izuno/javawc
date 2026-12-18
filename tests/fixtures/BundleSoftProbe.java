import java.lang.ref.WeakReference;
import java.util.ListResourceBundle;
import java.util.Locale;
import java.util.ResourceBundle;

public class BundleSoftProbe {
    private static final String BASE = "BundleSoftProbe$Words";
    private static byte[] scratch;
    private static int loads;

    public static class Words extends ListResourceBundle {
        public Words() { loads++; }
        protected Object[][] getContents() {
            return new Object[][] {{"key", "value"}};
        }
    }

    private static ResourceBundle lookup() {
        return ResourceBundle.getBundle(BASE, Locale.ROOT);
    }

    private static WeakReference<ResourceBundle> warm() {
        ResourceBundle bundle = lookup();
        if (lookup() != bundle || loads != 1) throw new AssertionError("live bundle");
        return new WeakReference<ResourceBundle>(bundle);
    }

    private static void checkOrdinary(WeakReference<ResourceBundle> previous) {
        System.gc();
        if (previous.get() == null) throw new AssertionError("ordinary collection");
    }

    public static void main(String[] args) {
        Locale.setDefault(Locale.ROOT);
        WeakReference<ResourceBundle> previous = warm();
        checkOrdinary(previous);
        // Do not upgrade the weak reference inside the allocation loop.
        for (int i = 0; i < 256; i++) {
            scratch = new byte[65536];
            scratch[0] = (byte)i;
        }
        ResourceBundle current = lookup();
        if (previous.get() == null) {
            if (loads != 2) throw new AssertionError("cleared row was not reloaded");
        } else {
            if (args.length != 0) throw new AssertionError("no pressure collection");
            if (current != previous.get() || loads != 1) throw new AssertionError("live row changed");
        }
        if (!"value".equals(current.getString("key")) || lookup() != current)
            throw new AssertionError("cache reuse");
        ResourceBundle.clearCache();
        if (lookup() == current) throw new AssertionError("eviction");
        System.out.println("bundle cache ok");
    }
}
