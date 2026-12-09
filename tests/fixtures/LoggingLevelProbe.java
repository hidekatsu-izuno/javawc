import java.util.ListResourceBundle;
import java.util.Locale;
import java.util.logging.Level;

public final class LoggingLevelProbe {
    static final class Custom extends Level {
        Custom(String name, int value, String bundle) { super(name, value, bundle); }
    }

    public static final class Names extends ListResourceBundle {
        @Override protected Object[][] getContents() {
            return new Object[][] { {"CUSTOM", "Custom Label"} };
        }
    }

    public static void main(String[] args) {
        Locale.setDefault(Locale.ENGLISH);
        for (Level level : new Level[] {Level.OFF, Level.SEVERE, Level.WARNING, Level.INFO,
                Level.CONFIG, Level.FINE, Level.FINER, Level.FINEST, Level.ALL}) {
            System.out.println(level + " " + level.intValue());
            System.out.println(Level.parse(level.getName()) == level);
        }
        System.out.println(Level.INFO.getResourceBundleName());
        System.out.println(Level.parse("+0800") == Level.INFO);
        System.out.println(Level.parse("\u0667\u0660\u0660") == Level.CONFIG);
        System.out.println(Level.parse("-2147483648") == Level.ALL);
        System.out.println(Level.parse("2147483647") == Level.OFF);
        System.out.println(Level.parse("001010").getName());
        System.out.println(Level.parse("1010") == Level.parse("001010"));
        Custom first = new Custom("CUSTOM", 865, Names.class.getName());
        Custom duplicate = new Custom("CUSTOM", 865, null);
        System.out.println(Level.parse("CUSTOM") == first);
        System.out.println(Level.parse("865") == first);
        System.out.println(first.equals(duplicate) + " " + (first.hashCode() == duplicate.hashCode()));
        System.out.println(first.getLocalizedName() + " " + (Level.parse("Custom Label") == first));
        System.out.println(new Custom("FALLBACK", 864, "absent.Bundle").getLocalizedName());
        for (Locale locale : new Locale[] {Locale.GERMAN, Locale.JAPANESE, Locale.FRANCE,
                new Locale("zh", "CN"), new Locale("zh", "TW"), new Locale("pt", "BR")}) {
            Locale.setDefault(locale);
            String warning = Level.WARNING.getLocalizedName();
            System.out.println(warning + " " + (Level.parse(warning) == Level.WARNING));
        }
        for (String invalid : new String[] {"2147483648", "-2147483649", "+", "", " 800", "info"}) {
            try {
                Level.parse(invalid);
                throw new AssertionError("Expected invalid level");
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
        }
    }
}
