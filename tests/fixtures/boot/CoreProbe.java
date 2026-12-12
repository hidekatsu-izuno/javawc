import org.springframework.core.io.ClassPathResource;
import org.springframework.core.SpringVersion;
import org.springframework.util.StringUtils;
import java.nio.charset.StandardCharsets;
public class CoreProbe {
    public static void main(String[] args) throws Exception {
        System.out.println(SpringVersion.getVersion());
        var resource = new ClassPathResource("test/../message.txt");
        System.out.println(resource.exists());
        System.out.println(resource.getContentAsString(StandardCharsets.UTF_8).trim());
        System.out.println(StringUtils.cleanPath("a/../b/c"));
    }
}
