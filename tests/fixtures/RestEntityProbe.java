import jakarta.ws.rs.client.Entity;
import jakarta.ws.rs.core.MediaType;
import jakarta.ws.rs.core.Variant;
import java.lang.annotation.Annotation;
import java.util.HashMap;
import java.util.Locale;

public class RestEntityProbe {
    public static void main(String[] args) {
        Entity<String> json = Entity.json("content");
        System.out.println(json.getEntity() + ":" + (json.getMediaType() == MediaType.APPLICATION_JSON_TYPE));
        System.out.println(json.getAnnotations().length + ":" + (json.getEncoding() == null));
        for (Entity<String> e : java.util.List.of(Entity.xml("x"), Entity.text("t"), Entity.html("h"), Entity.xhtml("hx"))) {
            MediaType t = e.getMediaType();
            System.out.println(t.getType() + "/" + t.getSubtype());
        }
        HashMap<String,String> inputs = new HashMap<>();
        inputs.put("Charset", "UTF-8");
        MediaType media = new MediaType("Text", "Plain", inputs);
        inputs.clear();
        System.out.println(media.getParameters().get("charset"));
        System.out.println(media.isCompatible(MediaType.TEXT_PLAIN_TYPE) + ":" + media.isCompatible(new MediaType("text", "*")));
        System.out.println(media.isCompatible(MediaType.APPLICATION_XML_TYPE) + ":" + media.isCompatible(null));
        MediaType changed = media.withCharset("US-ASCII");
        System.out.println(changed.getParameters().get("charset") + ":" + media.getParameters().get("charset"));
        try {
            media.getParameters().put("x", "y");
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        Variant variant = new Variant(media, "fr", "CA", "gzip");
        Annotation[] annotations = new Annotation[0];
        Entity<String> entity = Entity.entity("value", variant, annotations);
        System.out.println(entity.getLanguage().getCountry() + ":" + variant.getLanguageString() + ":" + entity.getEncoding());
        System.out.println((entity.getAnnotations() == annotations) + ":" + (entity.getVariant() == variant));
        System.out.println(variant.equals(new Variant(media, Locale.CANADA_FRENCH, "gzip")));
        try {
            new Variant(null, (Locale) null, null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("empty");
        }
    }
}
