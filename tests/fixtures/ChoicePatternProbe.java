import java.text.ChoiceFormat;

public class ChoicePatternProbe {
    public static void main(String[] args) {
        ChoiceFormat choice = new ChoiceFormat("0#initial");
        for (String pattern : new String[]{
                "0#a#b", "0#a<b", "0#a\u2264b", "0#'x<y'|1#'#'",
                "0#a||2#b", "|2#b", "1|2#combined", "0#ok|#missing", "2#a|1#b",
                " xyz #bad", "1.2.3#bad", " #bad", "0x1.0p-1D#half|1f#one"}) {
            try {
                choice.applyPattern(pattern);
                System.out.println("ok");
            } catch (IllegalArgumentException e) {
                System.out.println(e.getClass().getName() + " " + e.getMessage());
            }
            // Failed updates must leave the old alternatives intact.
            System.out.println(choice.getLimits().length + " " + choice.format(0) + " " + choice.format(2));
        }
    }
}
