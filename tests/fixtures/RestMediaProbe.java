import jakarta.ws.rs.client.Entity;
import jakarta.ws.rs.core.MediaType;

public class RestMediaProbe {
    public static void main(String[] args) {
        Entity<String> text = Entity.entity("body", "text/plain; charset=UTF-8; label=\"one; two\"");
        MediaType media = text.getMediaType();
        System.out.println(media.getType() + "/" + media.getSubtype());
        System.out.println(media.getParameters().get("charset") + ":" + media.getParameters().get("label"));
        System.out.println(MediaType.valueOf(media.toString()).equals(media));
        System.out.println(MediaType.valueOf("*/*").isCompatible(media));
        for (String invalid : new String[]{"text", "/plain", "text/plain; charset"}) {
            try {
                MediaType.valueOf(invalid);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println("rejected " + invalid);
            }
        }
    }
}
