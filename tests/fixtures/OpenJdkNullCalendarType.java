import java.time.format.*;
import java.util.Locale;

// Run with ChronologyDefaultsProbe, whose calendar type defaults to null.
public class OpenJdkNullCalendarType {
    public static void main(String[] args) {
        ChronologyDefaultsProbe cal = new ChronologyDefaultsProbe();
        for (String pattern : new String[] {"EEE", "MMM", "G", "a", "MM"}) {
            String text = pattern.equals("EEE") ? "Mon" : pattern.equals("MMM") ? "Feb" :
                    pattern.equals("G") ? "AD" : pattern.equals("a") ? "AM" : "02";
            try {
                DateTimeFormatter.ofPattern(pattern, Locale.US).withChronology(cal).parse(text);
                System.out.println(pattern + " OK");
            } catch (DateTimeParseException e) {
                System.out.println(pattern + " " + e.getCause());
            }
        }
    }
}
