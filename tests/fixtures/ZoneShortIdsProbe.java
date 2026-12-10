import java.lang.reflect.Modifier;
import java.time.ZoneId;
import java.util.HashMap;
import java.util.Map;

public final class ZoneShortIdsProbe {
    private static final String[] ABBREVIATIONS = {
        "ACT", "AET", "AGT", "ART", "AST", "BET", "BST", "CAT", "CNT", "CST",
        "CTT", "EAT", "ECT", "EST", "HST", "IET", "IST", "JST", "MIT", "MST",
        "NET", "NST", "PLT", "PNT", "PRT", "PST", "SST", "VST"
    };

    public static void main(String[] args) throws Exception {
        Map<String, String> aliases = ZoneId.SHORT_IDS;
        StringBuilder result = new StringBuilder();
        for (String id : ABBREVIATIONS) {
            String mapping = aliases.get(id);
            result.append(id).append('=').append(mapping).append('/')
                .append(ZoneId.of(id, aliases).getId()).append(' ');
        }
        System.out.println("size=" + aliases.size());
        System.out.println(result.toString());
        try {
            System.out.println("nullKey=" + aliases.get(null));
        } catch (NullPointerException expected) {
            System.out.println("nullKey=" + expected.getClass().getName());
        }
        try {
            aliases.put("NEW", "UTC");
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable=" + expected.getClass().getName());
        }
        try {
            aliases.entrySet().iterator().next().setValue("UTC");
        } catch (UnsupportedOperationException expected) {
            System.out.println("entry=" + expected.getClass().getName());
        }

        final int[] lookups = { 0 };
        Map<String, String> custom = new HashMap<String, String>() {
            @Override
            public String get(Object key) {
                lookups[0]++;
                return super.get(key);
            }
        };
        custom.put("alias", "America/Chicago");
        custom.put("UTC", null);
        System.out.println("delegate=" + ZoneId.of("alias", custom).getId()
            + "/" + ZoneId.of("UTC", custom).getId() + "/" + lookups[0]);
        try {
            ZoneId.of(null, null);
        } catch (NullPointerException expected) {
            System.out.println("nullId=" + expected.getMessage());
        }
        try {
            ZoneId.of("UTC", null);
        } catch (NullPointerException expected) {
            System.out.println("nullMap=" + expected.getMessage());
        }
        System.out.println("field=" + Modifier.toString(ZoneId.class.getField("SHORT_IDS").getModifiers())
            + "/" + (ZoneId.class.getField("SHORT_IDS").get(null) == aliases));
        System.out.println("signature=" + ZoneId.class.getMethod("of", String.class, Map.class)
            .getGenericParameterTypes()[1]);
    }
}
