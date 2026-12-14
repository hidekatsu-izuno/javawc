import java.net.URI;
import java.util.*;
import javax.print.attribute.*;
import javax.print.attribute.standard.*;

public final class PrintAttributeProbe {
    public static void main(String[] args) throws Exception {
        Copies copies = new Copies(4);
        JobName title = new JobName("document", Locale.ENGLISH);
        PrintRequestAttributeSet req = new HashPrintRequestAttributeSet();
        System.out.println(req.isEmpty());
        System.out.println(req.add(copies) + " " + req.add(new Copies(4)));
        System.out.println(req.add(title) + " " + req.size());
        System.out.println(req.get(Copies.class) + " " + title.getName() + " " + title.getLocale());
        System.out.println(title.getCategory() == JobName.class);
        System.out.println(req.containsValue(new JobName("document", Locale.ENGLISH)));
        System.out.println(req.containsKey(JobName.class) + " " + req.containsValue(new Copies(5)));
        PrintRequestAttributeSet copy = new HashPrintRequestAttributeSet(req);
        System.out.println(req.equals(copy) + " " + (req.hashCode() == copy.hashCode()));
        PrintRequestAttributeSet view = AttributeSetUtilities.unmodifiableView(copy);
        try { view.clear(); }
        catch (UnmodifiableSetException ex) { System.out.println("immutable"); }
        System.out.println(copy.remove(new Copies(9)) + " " + view.size());
        System.out.println(copy.addAll(req) + " " + view.toArray().length);
        try { req.add(new PrinterName("printer", Locale.ROOT)); }
        catch (ClassCastException ex) { System.out.println("marker"); }
        try { req.add(null); }
        catch (NullPointerException ex) { System.out.println("null"); }
        try { new Copies(0); }
        catch (IllegalArgumentException ex) { System.out.println("range"); }
        PrintServiceAttributeSet service = new HashPrintServiceAttributeSet(
            new PrintServiceAttribute[]{new PrinterName("printer", Locale.ENGLISH),
                new PrinterURI(new URI("ipp://example.test/p")), PrinterState.IDLE});
        System.out.println(service.get(PrinterName.class) + " " + service.get(PrinterURI.class)
            + " " + service.get(PrinterState.class));
        DocAttributeSet doc = new HashDocAttributeSet();
        doc.add(Sides.DUPLEX);
        doc.add(MediaSizeName.ISO_A4);
        System.out.println(doc.get(Sides.class) + " " + doc.get(Media.class));
        System.out.println(Sides.DUPLEX == Sides.TWO_SIDED_LONG_EDGE);
        System.out.println(OrientationRequested.LANDSCAPE.getValue() + " " + OrientationRequested.LANDSCAPE);
        PrintJobAttributeSet job = new HashPrintJobAttributeSet(JobState.COMPLETED);
        System.out.println(job.get(JobState.class));
        DateTimeAtCreation created = new DateTimeAtCreation(new Date(123));
        Date returned = created.getValue();
        returned.setTime(456);
        System.out.println(created.getValue().getTime());
        AttributeSet plain = new HashAttributeSet(service);
        System.out.println(plain.addAll(doc) + " " + plain.size());
        System.out.println(AttributeSetUtilities.verifyAttributeCategory(JobName.class, Attribute.class) == JobName.class);
    }
}
