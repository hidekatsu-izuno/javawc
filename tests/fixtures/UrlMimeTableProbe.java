import java.net.FileNameMap;
import java.net.URLConnection;

public class UrlMimeTableProbe {
    public static void main(String[] args) {
        String key = "content.types.user.table";
        System.setProperty(key, args[0]);
        FileNameMap table = URLConnection.getFileNameMap();
        System.setProperty(key, "missing");
        for (String name : new String[]{"file.png", "file.txt", "file.CUSTOM", "dir/file.extra",
                "file.hidden", "file.ext", "file.custom#part", "file.custom?x", "file.bare"}) {
            System.out.println(name + " " + table.getContentTypeFor(name)
                    + " " + URLConnection.guessContentTypeFromName(name));
        }
    }
}
