import java.io.Serializable;
import java.util.Currency;
import java.util.Locale;
import java.util.Set;
import java.util.TreeSet;

public final class CurrencyProbe {
    private static void check(Runnable action) {
        try {
            action.run();
        } catch (RuntimeException error) {
            System.out.println(error.getClass().getSimpleName() + "|" + error.getMessage());
        }
    }

    public static void main(String[] args) {
        Currency usd = Currency.getInstance("USD");
        Currency jpy = Currency.getInstance("JPY");
        Currency eur = Currency.getInstance("EUR");
        System.out.println((usd == Currency.getInstance(new String("USD"))) + "|"
                + (usd instanceof Serializable) + "|" + !usd.equals(jpy));
        Set<Currency> available = Currency.getAvailableCurrencies();
        TreeSet<String> facts = new TreeSet<>();
        boolean singleton = true;
        for (Currency currency : available) {
            String code = currency.getCurrencyCode();
            facts.add(code + "|" + currency.getNumericCode() + "|" + currency.getDefaultFractionDigits());
            singleton &= currency == Currency.getInstance(code);
        }
        for (String fact : facts) {
            System.out.println(fact);
        }
        available.clear();
        System.out.println(singleton + "|" + available.isEmpty() + "|"
                + (facts.size() == Currency.getAvailableCurrencies().size()));

        for (String tag : new String[] {"en-US", "en-GB", "fr-FR", "fr-CA", "de-DE", "ja-JP",
                "zh-Hans-CN", "ar-EG", "hi-IN", "zz-ZZ"}) {
            Locale locale = Locale.forLanguageTag(tag);
            System.out.println(tag + "|" + usd.getSymbol(locale) + "|" + eur.getDisplayName(locale)
                    + "|" + jpy.getSymbol(locale));
        }
        System.out.println(usd.getSymbol() + "|" + jpy.getDisplayName());
        Locale.setDefault(Locale.JAPAN);
        System.out.println(usd.getSymbol() + "|" + jpy.getDisplayName());

        for (String tag : new String[] {"en-US-u-cu-jpy", "en-US-u-rg-gbzzzz", "en-US-u-cu-fake-rg-gbzzzz",
                "en-US-u-cu-xxx-rg-gbzzzz", "fr-FR-u-rg-cazzzz", "und-u-cu-jpy", "en-AQ"}) {
            Locale locale = Locale.forLanguageTag(tag);
            check(() -> System.out.println(tag + "|" + Currency.getInstance(locale) + "|" + usd.getSymbol(locale)));
        }
        check(() -> Currency.getInstance((String) null));
        check(() -> Currency.getInstance((Locale) null));
        check(() -> Currency.getInstance("usd"));
        check(() -> Currency.getInstance("ZZZ"));
        check(() -> Currency.getInstance(Locale.ROOT));
        check(() -> Currency.getInstance(new Locale("", "QQ")));
        check(() -> usd.getDisplayName(null));
        check(() -> usd.getSymbol(null));
    }
}
