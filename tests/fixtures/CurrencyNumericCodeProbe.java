import java.util.Currency;

public final class CurrencyNumericCodeProbe {
    public static void main(String[] args) throws Exception {
        for (String code : new String[] {"ALL", "AUD", "USD", "XXX"}) {
            Currency currency = Currency.getInstance(code);
            System.out.println(currency + "|" + currency.getNumericCodeAsString());
        }
        System.out.println(Currency.class.getMethod("getAvailableCurrencies").getGenericReturnType().getTypeName());
    }
}
