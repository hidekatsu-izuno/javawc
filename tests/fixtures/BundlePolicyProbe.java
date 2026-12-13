import java.util.*;
import java.util.ResourceBundle.Control;

public class BundlePolicyProbe {
    public static class Words extends ListResourceBundle {
        protected Object[][] getContents() { return new Object[][]{{"base", "class"}}; }
    }

    static class Policy extends Control {
        int loads;
        public List<String> getFormats(String name) { return Collections.singletonList("custom"); }
        public List<Locale> getCandidateLocales(String name, Locale locale) {
            return Arrays.asList(Locale.FRENCH, Locale.ROOT);
        }
        public ResourceBundle newBundle(String name, Locale locale, String format, ClassLoader loader, boolean reload) {
            System.out.println(name + " " + locale + " " + format + " " + reload + " " + (++loads));
            if (locale.equals(Locale.ROOT)) return new Words();
            return new ListResourceBundle() {
                protected Object[][] getContents() { return new Object[][]{{"child", "fr"}}; }
            };
        }
        public long getTimeToLive(String name, Locale locale) { return TTL_DONT_CACHE; }
    }

    static class Timed extends Policy {
        int checks;
        public List<Locale> getCandidateLocales(String name, Locale locale) {
            return Collections.singletonList(Locale.ROOT);
        }
        public long getTimeToLive(String name, Locale locale) {
            return checks >= 2 ? 60000 : 0;
        }
        public boolean needsReload(String name, Locale locale, String format,
                                   ClassLoader loader, ResourceBundle bundle, long loaded) {
            System.out.println("check " + name + " " + locale + " " + format + " "
                    + (loader == getClass().getClassLoader()) + " " + bundle.getString("base")
                    + " " + (loaded > 0));
            return ++checks == 2;
        }
    }

    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        ClassLoader loader = BundlePolicyProbe.class.getClassLoader();
        String base = "BundlePolicyProbe$Words";
        for (List<String> formats : Arrays.asList(Control.FORMAT_DEFAULT, Control.FORMAT_CLASS, Control.FORMAT_PROPERTIES)) {
            for (Control policy : Arrays.asList(Control.getControl(formats), Control.getNoFallbackControl(formats))) {
                ResourceBundle.clearCache(loader);
                ResourceBundle b = ResourceBundle.getBundle(base, Locale.ITALY, policy);
                System.out.println(b.getLocale() + " " + b.getString("base") + " " + b.getBaseBundleName());
                System.out.println(b == ResourceBundle.getBundle(base, Locale.ITALY, loader, policy));
            }
        }
        ResourceBundle.clearCache();
        System.out.println(ResourceBundle.getBundle(base, Control.getControl(Control.FORMAT_PROPERTIES)).getString("base"));
        Control standard = Control.getControl(Control.FORMAT_DEFAULT);
        for (String format : Arrays.asList("java.class", "java.properties", "missing")) {
            for (long time : new long[]{1, Long.MAX_VALUE}) {
                System.out.println("modified " + format + " "
                        + standard.needsReload(base, Locale.ROOT, format, loader, new Words(), time));
            }
        }
        Timed timed = new Timed();
        ResourceBundle prior = null;
        for (int i = 0; i < 4; i++) {
            ResourceBundle current = ResourceBundle.getBundle("timed", Locale.ROOT, loader, timed);
            System.out.println("same " + (current == prior));
            prior = current;
        }
        Timed retry = new Timed() {
            public ResourceBundle newBundle(String name, Locale locale, String format,
                                            ClassLoader loader, boolean reload) {
                System.out.println("retry " + reload);
                return ++loads == 1 ? null : new Words();
            }
            public Locale getFallbackLocale(String name, Locale locale) { return null; }
        };
        try {
            ResourceBundle.getBundle("retry", Locale.ROOT, loader, retry);
            throw new AssertionError();
        } catch (MissingResourceException expected) { System.out.println("missing"); }
        System.out.println(ResourceBundle.getBundle("retry", Locale.ROOT, loader, retry).getString("base"));
        Policy family = new Policy() {
            public long getTimeToLive(String name, Locale locale) {
                return locale.equals(Locale.ROOT) ? 0 : TTL_NO_EXPIRATION_CONTROL;
            }
            public boolean needsReload(String name, Locale locale, String format,
                                       ClassLoader cl, ResourceBundle bundle, long loaded) {
                return true;
            }
        };
        ResourceBundle first = ResourceBundle.getBundle("family", Locale.FRENCH, loader, family);
        ResourceBundle second = ResourceBundle.getBundle("family", Locale.FRENCH, loader, family);
        System.out.println("parent replaced " + (first != second));
        Policy custom = new Policy();
        for (int i = 0; i < 2; i++) {
            ResourceBundle b = ResourceBundle.getBundle("my.Messages", Locale.CANADA, loader, custom);
            System.out.println(b.getString("base") + " " + b.getString("child") + " " + b.getLocale());
        }
        try {
            ResourceBundle.getBundle("invalid", new Policy() {
                public List<String> getFormats(String name) { return Collections.emptyList(); }
            });
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
