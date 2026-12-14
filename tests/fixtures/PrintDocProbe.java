import javax.print.Doc;
import javax.print.DocFlavor;
import javax.print.SimpleDoc;
import javax.print.attribute.HashDocAttributeSet;
import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.io.Reader;
import java.io.StringReader;

public class PrintDocProbe {
    static void show(DocFlavor flavor) {
        System.out.println(flavor);
        System.out.println(flavor.getMimeType() + " " + flavor.getMediaType() + " " + flavor.getMediaSubtype());
        System.out.println(flavor.getRepresentationClassName() + " " + flavor.getParameter("Charset"));
        System.out.println(flavor.hashCode() + " " + flavor.equals(new DocFlavor(flavor.getMimeType(), flavor.getRepresentationClassName())));
    }

    static void read(Object data, DocFlavor flavor) throws Exception {
        Doc doc = new SimpleDoc(data, flavor, null);
        System.out.println((data == doc.getPrintData()) + " " + (flavor == doc.getDocFlavor()) + " " + doc.getAttributes());
        Reader reader = doc.getReaderForText();
        InputStream stream = doc.getStreamForBytes();
        if (reader != null) System.out.println("reader " + reader.read() + " " + (reader == doc.getReaderForText()) + " " + doc.getReaderForText().read());
        if (stream != null) System.out.println("stream " + stream.read() + " " + (stream == doc.getStreamForBytes()) + " " + doc.getStreamForBytes().read());
    }

    public static void main(String[] args) throws Exception {
        System.out.println(DocFlavor.hostEncoding);
        show(DocFlavor.BYTE_ARRAY.TEXT_PLAIN_UTF_8);
        show(DocFlavor.INPUT_STREAM.PDF);
        show(DocFlavor.URL.GIF);
        show(DocFlavor.CHAR_ARRAY.TEXT_HTML);
        show(DocFlavor.READER.TEXT_PLAIN);
        show(DocFlavor.STRING.TEXT_HTML);
        show(DocFlavor.SERVICE_FORMATTED.PRINTABLE);
        show(new DocFlavor.SERVICE_FORMATTED("my.Sample"));
        DocFlavor a = new DocFlavor.STRING("Text (comment)/PLAIN; Q=word; Charset=UTF-8; A=\"b c\"");
        show(a);
        System.out.println(a.getParameter("Q") + " " + a.getParameter("A") + " " + a.getParameter("missing"));
        System.out.println(a.equals(DocFlavor.STRING.TEXT_PLAIN));
        System.out.println(a.equals(null));
        System.out.println(new DocFlavor.BYTE_ARRAY("application/Octet-stream").equals(DocFlavor.BYTE_ARRAY.AUTOSENSE));
        try { new DocFlavor("oops", "[B"); }
        catch (IllegalArgumentException ex) { System.out.println("bad mime"); }
        try { new SimpleDoc("xyz", DocFlavor.BYTE_ARRAY.PDF, null); }
        catch (IllegalArgumentException ex) { System.out.println("bad data"); }
        read("ab", DocFlavor.STRING.TEXT_PLAIN);
        read("cd".toCharArray(), DocFlavor.CHAR_ARRAY.TEXT_PLAIN);
        read(new StringReader("ef"), DocFlavor.READER.TEXT_PLAIN);
        read(new byte[]{1, 2}, DocFlavor.BYTE_ARRAY.PNG);
        read(new ByteArrayInputStream(new byte[]{3, 4}), DocFlavor.INPUT_STREAM.JPEG);
        HashDocAttributeSet set = new HashDocAttributeSet();
        Doc doc = new SimpleDoc("data", DocFlavor.STRING.TEXT_PLAIN, set);
        System.out.println(doc.getAttributes().isEmpty());
        try { doc.getAttributes().clear(); }
        catch (javax.print.attribute.UnmodifiableSetException ex) { System.out.println("read only"); }
    }
}
