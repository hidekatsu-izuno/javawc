import java.util.*;
import java.net.http.HttpHeaders;

public class TreeMapHeaderProbe {
    static void inspect(Map<String,List<String>> map) {
        System.out.println(map.keySet() + " " + map.get("KEY") + " " + map.containsKey("abc"));
        System.out.println(map.entrySet().contains(Map.entry("ABC", List.of("a"))) + " "
                + map.keySet().contains("KEY") + " " + map.getOrDefault("Z", List.of()));
    }
    public static void main(String[] args) {
        Map<String,List<String>> headers = HttpHeaders.of(Map.of("z", List.of("z"),
                "Abc", List.of("a"), "key", List.of("k"), "B", List.of("b")), (k,v) -> true).map();
        for (int offset = 0; offset < 4; ++offset) {
            Map<String,List<String>> map = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
            String[] names = {"Abc","B","key","z"};
            for (int i = 0; i < 4; ++i) {
                String name = names[(i + offset) % 4];
                map.put(name, headers.get(name));
            }
            inspect(Collections.unmodifiableMap(map));
            inspect(map);
            map.keySet().remove("KEY");
            System.out.println(map.keySet().contains("key") + "/" + map.size());
            map.entrySet().remove(Map.entry("ABC", List.of("a")));
            System.out.println(map);
        }
    }
}
