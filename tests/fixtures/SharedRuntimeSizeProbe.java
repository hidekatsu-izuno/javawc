import imagestate.SharedBuiltinStateProbe;
import java.util.ArrayList;

public class SharedRuntimeSizeProbe {
    static String pair(String left, String right) {
        return new StringBuilder().append(left).append(right).toString();
    }

    static int scan(ArrayList<String> values) {
        int result = 0;
        for (String s : values) {
            result = result * 31 + (s == null ? -1 : s.length());
        }
        return result;
    }

    public static void main(String[] args) throws Exception {
        ArrayList<String> values = new ArrayList<>();
        values.add(pair("abc", null));
        values.add(null);
        values.add(pair(null, "前"));
        System.out.println(values);
        System.out.println(scan(values));
        SparseSwitchProbe.main(args);
        SharedBuiltinStateProbe.main(args);
    }
}
