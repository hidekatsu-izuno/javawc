import java.util.Arrays;
import java.util.Currency;
import java.util.Set;
import java.util.TimeZone;

public class AvailableStreamsProbe {
    public static void main(String[] args) {
        System.out.println(Arrays.equals(TimeZone.getAvailableIDs(), TimeZone.availableIDs().toArray()));
        for (int offset : new int[]{0, 20700000, 32400000, 1}) {
            System.out.println(Arrays.equals(TimeZone.getAvailableIDs(offset),
                    TimeZone.availableIDs(offset).toArray()));
        }
        Set<Currency> all = Currency.getAvailableCurrencies();
        System.out.println(Currency.availableCurrencies().count());
        for (Object currency : Currency.availableCurrencies().toArray()) {
            if (!all.remove(currency)) throw new AssertionError(currency);
        }
        System.out.println(all.isEmpty());
        System.out.println(Currency.availableCurrencies().anyMatch(c -> "JPY".equals(c.getCurrencyCode())));
    }
}
