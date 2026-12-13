import java.util.*;
import java.util.ResourceBundle.Control;

public class BundleControlProbe {
    public static class Words extends ListResourceBundle {
        protected Object[][] getContents() { return new Object[][]{{"value", "class"}}; }
    }

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        for (List<String> formats : Arrays.asList(Control.FORMAT_DEFAULT, Control.FORMAT_CLASS, Control.FORMAT_PROPERTIES)) {
            Control normal = Control.getControl(formats);
            Control fixed = Control.getNoFallbackControl(formats);
            System.out.println(normal.getFormats("base") + " " + (formats == normal.getFormats("base")));
            System.out.println(normal == Control.getControl(new ArrayList<>(formats)));
            System.out.println(fixed == Control.getNoFallbackControl(formats));
            System.out.println(normal.getFallbackLocale("base", Locale.FRANCE) + " "
                    + normal.getFallbackLocale("base", Locale.US) + " " + fixed.getFallbackLocale("base", Locale.FRANCE));
            try {
                formats.add("bad");
                throw new AssertionError();
            } catch (UnsupportedOperationException expected) { System.out.println("immutable"); }
        }
        try {
            Control.getControl(Collections.singletonList("custom"));
            throw new AssertionError();
        } catch (IllegalArgumentException expected) { System.out.println("bad formats"); }
        Control control = Control.getControl(Control.FORMAT_DEFAULT);
        for (Locale locale : new Locale[]{Locale.ROOT, Locale.CANADA_FRENCH, Locale.CHINA,
                Locale.forLanguageTag("zh-Hant"), new Locale("no", "NO", "NY"),
                new Locale("en", "US", "POSIX_EXTRA"), new Locale("", "GB")}) {
            List<Locale> candidates = control.getCandidateLocales("demo.Labels", locale);
            String name = control.toBundleName("demo.Labels", locale);
            System.out.println(control.toResourceName(name, "properties") + " " + candidates);
            candidates.clear();
            System.out.println(control.getCandidateLocales("demo.Labels", locale).size());
        }
        String base = "BundleControlProbe$Words";
        ClassLoader loader = BundleControlProbe.class.getClassLoader();
        System.out.println(control.getTimeToLive(base, Locale.US));
        System.out.println(control.newBundle(base, Locale.ROOT, "java.class", loader, false).getString("value"));
        System.out.println(control.newBundle(base, Locale.FRENCH, "java.properties", loader, false).getString("value"));
        ClassLoader reloadLoader = new ClassLoader(loader) {
            public java.io.InputStream getResourceAsStream(String name) {
                throw new AssertionError("reload should open the URL directly");
            }
        };
        System.out.println(control.newBundle(base, Locale.FRENCH, "java.properties", reloadLoader, true).getString("value"));
        System.out.println(control.newBundle(base, Locale.ITALY, "java.class", loader, false));
    }
}
