import java.util.Locale;
import java.util.ResourceBundle;

public class BundleScriptParentProbe {
    private static final String BASE = "ValidationMessages";
    private static ResourceBundle lookup(Locale locale, int mode) {
        switch (mode) {
        case 0: return ResourceBundle.getBundle(BASE);
        case 1: return ResourceBundle.getBundle(BASE, locale);
        case 2: return ResourceBundle.getBundle(BASE, locale, BundleScriptParentProbe.class.getClassLoader());
        default: return ResourceBundle.getBundle(BASE, locale,
            ResourceBundle.Control.getControl(ResourceBundle.Control.FORMAT_PROPERTIES));
        }
    }
    public static void main(String[] args) {
        boolean reference = args.length != 0;
        Locale original = Locale.getDefault();
        try {
            for (int mode = 0; mode < 4; mode++) {
                ResourceBundle.clearCache();
                ResourceBundle previous = null;
                String priorRegion = null;
                for (String tag : new String[]{"sr-Latn", "sr-Latn-ME", "sr-Latn", "sr-Latn-RS",
                        "sr-Latn", "zh-Hans", "zh-Hans-TW", "zh-Hans", "zh-Hans-TW"}) {
                    Locale locale = Locale.forLanguageTag(tag);
                    Locale.setDefault(locale);
                    // The reference supplies each lookup's independently resolved parent.
                    if (reference) ResourceBundle.clearCache();
                    ResourceBundle current = lookup(locale, mode);
                    String region = current.getString("region");
                    if (previous != null && !previous.getString("region").equals(priorRegion))
                        throw new AssertionError("published parent changed");
                    System.out.println(mode + " " + tag + " " + region + " " + current.getString("script")
                        + " " + (current == lookup(locale, mode)));
                    previous = current;
                    priorRegion = region;
                }
            }
        } finally {
            Locale.setDefault(original);
        }
    }
}
