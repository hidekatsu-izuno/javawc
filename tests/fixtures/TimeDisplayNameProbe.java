import java.time.DayOfWeek;
import java.time.Month;
import java.time.chrono.Era;
import java.time.chrono.IsoChronology;
import java.time.chrono.IsoEra;
import java.time.format.TextStyle;
import java.util.Locale;

public class TimeDisplayNameProbe {
    static void names(Locale locale) {
        System.out.println(locale.toLanguageTag());
        for (TextStyle style : TextStyle.values()) {
            System.out.println(style);
            System.out.println(IsoChronology.INSTANCE.getDisplayName(style, locale));
            for (Era era : IsoEra.values()) System.out.println(era.getDisplayName(style, locale));
            for (Month month : Month.values()) System.out.println(month.getDisplayName(style, locale));
            for (DayOfWeek day : DayOfWeek.values()) System.out.println(day.getDisplayName(style, locale));
        }
    }
    public static void main(String[] args) {
        for (TextStyle style : TextStyle.values()) {
            System.out.println(style);
            System.out.println(style.isStandalone());
            System.out.println(style.asStandalone());
            System.out.println(style.asNormal());
            System.out.println(style == TextStyle.valueOf(style.name()));
        }
        for (String tag : new String[]{"und", "en-US", "ja-JP", "de-DE", "fr-FR", "ru-RU",
                "pl-PL", "zh-CN", "ko-KR", "es-ES", "ar-EG", "th-TH"}) {
            names(Locale.forLanguageTag(tag));
        }
        Era extra = () -> 7;
        System.out.println(extra.getDisplayName(TextStyle.FULL, Locale.US));
        try { IsoEra.BCE.getDisplayName(null, Locale.US); }
        catch (NullPointerException e) { System.out.println(e); }
        try { IsoEra.CE.getDisplayName(TextStyle.FULL, null); }
        catch (NullPointerException e) { System.out.println(e); }
        try { IsoChronology.INSTANCE.getDisplayName(null, Locale.US); }
        catch (NullPointerException e) { System.out.println(e); }
    }
}
