import java.util.Locale;
import java.util.Locale.IsoCountryCode;
import java.util.Set;

public class LocaleIsoCountriesProbe {
    public static void main(String[] args) {
        for (IsoCountryCode kind : IsoCountryCode.values()) {
            Set<String> codes = Locale.getISOCountries(kind);
            int hash = 0;
            for (String code : codes) hash += code.hashCode();
            System.out.println(kind.name() + "/" + codes.size() + "/" + hash + "/"
                    + codes.contains("JP") + "/" + codes.contains("JPN") + "/" + codes.contains("ANHH"));
            System.out.println(codes == Locale.getISOCountries(IsoCountryCode.valueOf(kind.name())));
            try {
                codes.add("XX");
                System.out.println("mutable");
            } catch (UnsupportedOperationException expected) {
                System.out.println("immutable");
            }
        }
        try {
            Locale.getISOCountries(null);
            System.out.println("accepted null");
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}
