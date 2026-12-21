import java.util.*;

public class BundleInternalProbe {
    public static void main(String[] args) {
        Locale.setDefault(Locale.ROOT);
        for (String name : new String[]{
                "sun.util.logging.resources.logging",
                "sun.util.resources.CurrencyNames",
                "sun.util.resources.LocaleNames",
                "sun.util.resources.TimeZoneNames",
                "sun.text.resources.FormatData",
                "sun.security.util.Resources",
                "com.sun.accessibility.internal.resources.accessibility",
                "javax.accessibility.AccessibleResourceBundle"}) {
            boolean history = args.length > 0 && "history".equals(args[0]);
            Locale[] requests = history
                ? new Locale[]{Locale.ROOT, Locale.ROOT, Locale.JAPAN, Locale.JAPAN, Locale.JAPAN, Locale.ROOT}
                : new Locale[]{Locale.ROOT, Locale.JAPAN};
            boolean locales = args.length > 0 && "locales".equals(args[0]);
            if (locales) {
                requests = new Locale[] { Locale.ROOT, Locale.US, Locale.UK, Locale.GERMANY,
                    Locale.FRANCE, Locale.CHINA, Locale.TAIWAN, Locale.JAPAN, Locale.KOREA,
                    Locale.ITALY, new Locale("es"), new Locale("pt", "BR"), new Locale("sv") };
            }
            for (int i = 0; i < requests.length; i++) {
                if (locales) {
                    ResourceBundle.clearCache();
                    try {
                        ResourceBundle.getBundle(name, Locale.ROOT);
                    } catch (MissingResourceException expected) {
                        // Hide the root's first failure so this exercises translated candidates.
                    }
                }
                if (history && (i == 0 || i == 4)) ResourceBundle.clearCache();
                Locale locale = requests[i];
                if (history) System.out.print(i + " ");
                try {
                    ResourceBundle b = ResourceBundle.getBundle(name, locale);
                    System.out.println(name + " " + locale + " " + b.getClass().getName()
                        + " " + b.getLocale() + " " + b.keySet().size());
                } catch (MissingResourceException e) {
                    Throwable cause = e.getCause();
                    System.out.println(name + " " + locale + " missing "
                        + (cause == null ? "-" : cause.getClass().getName()));
                }
            }
        }
    }
}
