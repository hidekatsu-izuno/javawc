import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.Locale;

public class ValidationScriptProbe {
    @NotNull(message="{combined}") String title;

    public static void main(String[] args) {
        Locale original = Locale.getDefault();
        try {
            for (String tag : args.length != 0 ? args : new String[]{
                    "sr-Latn-RS", "sr-Latn-ME", "sr-Cyrl-RS", "sr-RS", "sr-Latn-RS-u-nu-latn",
                    "zh-TW", "zh-Hant", "zh-Hant-TW", "zh-HK", "zh-CN", "zh-Hans-TW",
                    "zh-Hant-HK", "zh", "he-IL", "en-US"}) {
                Locale.setDefault(Locale.forLanguageTag(tag));
                try (ValidatorFactory f = Validation.buildDefaultValidatorFactory()) {
                    Locale.setDefault(Locale.ROOT);
                    for (var error : f.getValidator().validate(new ValidationScriptProbe()))
                        System.out.println(tag + " " + error.getMessage());
                }
            }
        } finally {
            Locale.setDefault(original);
        }
    }
}
