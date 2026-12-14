import java.awt.RenderingHints;
import java.awt.RenderingHints.Key;
import java.lang.ref.WeakReference;
import static java.awt.RenderingHints.*;

public class RenderingHintsProbe {
    static class CustomKey extends Key {
        CustomKey(int id) { super(id); }
        int id() { return intKey(); }
        public boolean isCompatibleValue(Object value) { return value instanceof String; }
    }

    static class OtherKey extends CustomKey {
        OtherKey(int id) { super(id); }
    }

    static void duplicate(int id) {
        CustomKey first = new CustomKey(id);
        OtherKey other = new OtherKey(id);
        for (int i = 0; i < 2; i++) {
            try {
                if (i == 0) new CustomKey(id);
                else new OtherKey(id);
                throw new AssertionError("duplicate accepted");
            } catch (IllegalArgumentException expected) {
                Class<?> type = i == 0 ? first.getClass() : other.getClass();
                String message = type.getName() + "@"
                        + Integer.toHexString(System.identityHashCode(type))
                        + ":" + Integer.toHexString(id) + " already registered";
                System.out.println(message.equals(expected.getMessage()));
            }
        }
        System.out.println(first.id() + ":" + other.id());
    }

    static WeakReference<CustomKey> temporary() {
        return new WeakReference<>(new CustomKey(789));
    }

    static void reuse() {
        WeakReference<CustomKey> old = temporary();
        System.gc();
        // Collection is optional. A cleared key releases its id, and a
        // still-live key must continue to block duplicate registrations.
        CustomKey live = old.get();
        try {
            new CustomKey(789);
            System.out.println(live == null);
        } catch (IllegalArgumentException duplicate) {
            System.out.println(live != null && live.id() == 789);
        }
    }

    static void check(Key key, Object value) {
        System.out.println(key + " / " + value + " / " + key.isCompatibleValue(value));
    }

    public static void main(String[] args) throws Exception {
        check(KEY_RENDERING, VALUE_RENDER_QUALITY);
        check(KEY_ANTIALIASING, VALUE_ANTIALIAS_ON);
        check(KEY_DITHERING, VALUE_DITHER_DEFAULT);
        check(KEY_TEXT_ANTIALIASING, VALUE_TEXT_ANTIALIAS_LCD_VRGB);
        check(KEY_INTERPOLATION, VALUE_INTERPOLATION_BILINEAR);
        check(KEY_ALPHA_INTERPOLATION, VALUE_ALPHA_INTERPOLATION_DEFAULT);
        check(KEY_COLOR_RENDERING, VALUE_COLOR_RENDER_SPEED);
        check(KEY_STROKE_CONTROL, VALUE_STROKE_NORMALIZE);
        check(KEY_FRACTIONALMETRICS, VALUE_FRACTIONALMETRICS_ON);
        check(KEY_FRACTIONALMETRICS, VALUE_TEXT_ANTIALIAS_GASP);
        check(KEY_ANTIALIASING, null);
        check(KEY_INTERPOLATION, "unknown");
        for (int contrast : new int[] {99, 100, 250, 251}) {
            check(KEY_TEXT_LCD_CONTRAST, Integer.valueOf(contrast));
        }
        check(KEY_TEXT_LCD_CONTRAST, "150");
        duplicate(1);
        duplicate(-1);
        duplicate(Integer.MIN_VALUE);
        reuse();
        CustomKey a = new CustomKey(123);
        CustomKey b = new CustomKey(124);
        System.out.println(a.id() + ":" + a.equals(a) + ":" + a.equals(b));
        System.out.println(a.hashCode() == System.identityHashCode(a));
        System.out.println(a.isCompatibleValue("yes"));
        try {
            Key resolution = (Key) RenderingHints.class.getField("KEY_RESOLUTION_VARIANT").get(null);
            check(resolution, RenderingHints.class.getField("VALUE_RESOLUTION_VARIANT_DEFAULT").get(null));
        } catch (NoSuchFieldException expected) {
            System.out.println("no resolution key");
        }
    }
}
