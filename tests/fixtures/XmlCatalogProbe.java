import java.io.InputStream;
import java.net.URI;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import javax.xml.catalog.*;
import javax.xml.catalog.CatalogFeatures.Feature;
import javax.xml.catalog.CatalogResolver.NotFoundAction;
import javax.xml.stream.XMLResolver;
import javax.xml.transform.sax.SAXSource;
import org.xml.sax.InputSource;

public class XmlCatalogProbe {
    private static final String HEADER = "<catalog xmlns='urn:oasis:names:tc:entity:xmlns:xml:catalog'>";
    private static void check(boolean expected) {
        if (!expected) throw new AssertionError();
    }
    private static void invalid(Runnable task) {
        try {
            task.run();
            throw new AssertionError();
        } catch (IllegalArgumentException | NullPointerException | CatalogException error) {
            System.out.println(error.getClass().getName());
        }
    }
    private static void features() {
        CatalogFeatures defaults = CatalogFeatures.defaults();
        for (Feature f : Feature.values()) {
            System.out.println(f + " " + f.getPropertyName() + " " + f.defaultValue() + " " + defaults.get(f));
            check(Feature.valueOf(f.name()) == f);
        }
        CatalogFeatures.Builder builder = CatalogFeatures.builder().with(Feature.PREFER, "system");
        CatalogFeatures before = builder.build();
        CatalogFeatures after = builder.with(Feature.PREFER, "public").build();
        System.out.println(before.get(Feature.PREFER) + " " + after.get(Feature.PREFER));
        invalid(() -> builder.with(Feature.PREFER, "SYSTEM"));
        invalid(() -> builder.with(Feature.RESOLVE, "other"));
        invalid(() -> builder.with(Feature.DEFER, "yes"));
        invalid(() -> builder.with(Feature.FILES, "relative.xml"));
        invalid(() -> builder.with(Feature.FILES, null));
        invalid(() -> defaults.get(null));
        invalid(() -> CatalogManager.catalog(defaults, URI.create("relative.xml")));
        for (NotFoundAction action : NotFoundAction.values()) {
            System.out.println(action.name() + " " + action);
            check(NotFoundAction.getType(action.toString()) == action);
            check(NotFoundAction.valueOf(action.name()) == action);
        }
        invalid(() -> NotFoundAction.getType("bad"));
        IllegalArgumentException cause = new IllegalArgumentException("reason");
        CatalogException wrapped = new CatalogException("wrapped", cause);
        check(wrapped.getCause() == cause);
        System.out.println(wrapped.getMessage() + " " + new CatalogException("message").getMessage());
    }

    public static void main(String[] args) throws Exception {
        features();
        Path encoded = Path.of("encoded.xml");
        String xml = "<?xml version='1.0' encoding='Shift_JIS'?>" + HEADER
                + "<public publicId='-//Local//\u301c' uri='https://example.org/wave'/></catalog>";
        Files.write(encoded, xml.getBytes("Shift_JIS"));
        Catalog mapped = CatalogManager.catalog(CatalogFeatures.defaults(), encoded.toUri());
        System.out.println(mapped.matchPublic("-//Local//\u301c"));
        System.out.println(mapped.matchPublic("-//Local//\uff5e"));
        Files.writeString(Path.of("body.txt"), "resolved");
        Files.writeString(Path.of("extra.xml"), HEADER +
                "<system systemId='urn:other' uri='https://example.org/extra'/></catalog>");
        Files.writeString(Path.of("delegate.xml"), HEADER +
                "<system systemId='urn:s:item' uri='https://example.org/system'/>" +
                "<public publicId='-//Local//EN' uri='https://example.org/pub'/>" +
                "<uri name='urn:u:item' uri='https://example.org/uri'/></catalog>");
        Path file = Path.of("catalog.xml");
        Files.writeString(file, HEADER +
                "<system systemId='urn:test' uri='body.txt'/>" +
                "<public publicId='-//Example//EN' uri='https://example.org/public'/>" +
                "<uri name='urn:doc' uri='https://example.org/doc'/>" +
                "<rewriteSystem systemIdStartString='https://old/' rewritePrefix='https://new/'/>" +
                "<rewriteSystem systemIdStartString='https://old/test/' rewritePrefix='https://specific/'/>" +
                "<systemSuffix systemIdSuffix='file.dtd' uri='https://example.org/file'/>" +
                "<group xml:base='https://example.org/nested/'>" +
                "<rewriteURI uriStartString='urn:prefix:' rewritePrefix='docs/'/>" +
                "<uriSuffix uriSuffix='.xsl' uri='style.xsl'/></group>" +
                "<delegateSystem systemIdStartString='urn:s:' catalog='delegate.xml'/>" +
                "<delegatePublic publicIdStartString='-//Local' catalog='delegate.xml'/>" +
                "<delegateURI uriStartString='urn:u:' catalog='delegate.xml'/>" +
                "<nextCatalog catalog='extra.xml'/></catalog>");
        URI uri = file.toUri();
        CatalogFeatures settings = CatalogFeatures.builder().with(Feature.FILES, uri.toString())
                .with(Feature.DEFER, "false").build();
        Catalog catalog = CatalogManager.catalog(settings);
        System.out.println(catalog.matchSystem("urn:test").endsWith("/body.txt"));
        System.out.println(catalog.matchPublic("-//Example//EN"));
        System.out.println(catalog.matchURI("urn:doc"));
        System.out.println(catalog.matchSystem("https://old/test/here"));
        System.out.println(catalog.matchSystem("https://other/file.dtd"));
        System.out.println(catalog.matchURI("urn:prefix:name"));
        System.out.println(catalog.matchURI("sheet.xsl"));
        System.out.println(catalog.matchSystem("urn:s:item"));
        System.out.println(catalog.matchPublic("-//Local//EN"));
        System.out.println(catalog.matchURI("urn:u:item"));
        System.out.println(catalog.matchURI("unresolved"));
        System.out.println(catalog.catalogs().count());
        CatalogResolver resolver = CatalogManager.catalogResolver(catalog);
        System.out.println(resolver.resolveEntity(null, "urn:other").getSystemId());
        System.out.println(resolver.resolveEntity("-//Example//EN", "unknown").getSystemId());
        System.out.println(resolver.resolve("urn:doc#fragment", null).getSystemId());
        System.out.println(resolver.resolveResource(null, null, null, "urn:test", null)
                .getSystemId().endsWith("/body.txt"));
        try (InputStream stream = resolver.resolveEntity(null, "urn:test", null, null)) {
            check(Arrays.equals(stream.readAllBytes(), "resolved".getBytes()));
        }
        XMLResolver stax = resolver;
        try (InputStream stream = (InputStream) stax.resolveEntity(null, "urn:test", null, null)) {
            System.out.println(stream.read());
        }
        invalid(() -> resolver.resolveEntity(null, null));
        invalid(() -> resolver.resolveEntity(null, "unresolved"));
        invalid(() -> resolver.resolve("unresolved", null));
        CatalogResolver ignored = CatalogManager.catalogResolver(catalog, NotFoundAction.IGNORE);
        InputSource empty = ignored.resolveEntity(null, "unresolved");
        System.out.println(empty.getCharacterStream().read());
        System.out.println(((SAXSource) ignored.resolve("unresolved", null)).getInputSource().getCharacterStream().read());
        CatalogResolver fallback = CatalogManager.catalogResolver(CatalogFeatures.builder()
                .with(Feature.RESOLVE, "continue").build(), uri);
        System.out.println(fallback.resolve("other.xml", "https://example.org/dir/").getSystemId());
        System.out.println(fallback.resolveEntity(null, "unresolved") == null);
        Catalog emptyCatalog = CatalogManager.catalog(CatalogFeatures.defaults());
        check(emptyCatalog.matchSystem("nothing") == null);
        System.out.println(emptyCatalog.catalogs().count());
    }
}
