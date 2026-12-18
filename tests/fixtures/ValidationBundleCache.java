import java.util.*;
public class ValidationBundleCache {
    public static void main(String[] args) {
        System.out.println(System.getProperty("java.version"));
        for (String tag : new String[]{"sr-Latn", "sr-Latn-ME", "sr-Latn", "zh-Hans", "zh-Hans-TW", "zh-Hans"}) {
            Locale locale = Locale.forLanguageTag(tag);
            Locale.setDefault(locale);
            ResourceBundle bundle = ResourceBundle.getBundle("ValidationMessages", locale);
            System.out.println(tag+" "+bundle.getString("region"));
        }
    }
}
