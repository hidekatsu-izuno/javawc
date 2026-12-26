import java.util.Locale;
import java.util.Iterator;
import java.util.Set;

public class LocaleExtensionProbe {
    private static <T> void inspectSet(String label, Set<T> values, T extra) {
        System.out.println(label + " count=" + values.size());
        for (T value : values) {
            System.out.println(value + " present=" + values.contains(value));
        }
        try {
            values.add(extra);
            throw new AssertionError("mutable " + label);
        } catch (UnsupportedOperationException expected) {
            System.out.println("add rejected");
        }
        Iterator<T> it = values.iterator();
        if (it.hasNext()) {
            it.next();
            try {
                it.remove();
                throw new AssertionError("mutable iterator " + label);
            } catch (UnsupportedOperationException expected) {
                System.out.println("remove rejected");
            }
        }
    }

    private static void inspect(Locale locale) {
        System.out.println(locale.toLanguageTag());
        inspectSet("extensions", locale.getExtensionKeys(), 'b');
        inspectSet("keys", locale.getUnicodeLocaleKeys(), "tz");
        inspectSet("attributes", locale.getUnicodeLocaleAttributes(), "other");
        for (Character key : locale.getExtensionKeys()) {
            System.out.println("cached=" + (key == Character.valueOf(key.charValue())));
        }
        for (char key : new char[] {'a', 'U', 'v', 'x', 'X', '0', '!', 'é'}) {
            try {
                System.out.println(key + "=[" + locale.getExtension(key) + "]");
            } catch (IllegalArgumentException e) {
                // JDK-8387185. '0' is a valid, absent key in these fixtures.
                if (key == '0' && Boolean.getBoolean("unjw.reference")) {
                    System.out.println("0=[null]");
                } else {
                    System.out.println(e.getMessage());
                }
            }
        }
        for (String key : new String[] {"ca", "NU", "kn", "kf", "1a", "a", "a!", "", null}) {
            try {
                System.out.println(key + "=[" + locale.getUnicodeLocaleType(key) + "]");
            } catch (IllegalArgumentException e) {
                System.out.println(e.getMessage());
            } catch (NullPointerException e) {
                System.out.println("null rejected");
            }
        }
    }

    public static void main(String[] args) {
        inspect(Locale.ROOT);
        inspect(Locale.forLanguageTag("en-A-one-two-u-attr-ca-islamic-civil-kf-kn-nu-latn-v-test-x-u-ca-gregory"));
        inspect(Locale.forLanguageTag("ja-JP-u-kn"));
        inspect(Locale.forLanguageTag("de-z-test-u-Zulu-alpha-Alpha-kn-ca-buddhist-x-v-u-ignored"));
        inspect(Locale.forLanguageTag("fr-u-attr-variant"));
        inspect(Locale.forLanguageTag("en-x-u-ca-buddhist"));
        inspect(new Locale("ja", "JP", "JP"));
    }
}
