import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class RegexRegionPairProbe {
    public static void main(String[] args) {
        Matcher m = Pattern.compile("((?:猫|猫猫)+)(😀|x)").matcher("猫猫😀").region(1, 3);
        System.out.println("region end=" + m.regionEnd() + " match end=" + (m.find() ? m.end() : -1));
    }
}
