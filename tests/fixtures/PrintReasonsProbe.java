import java.awt.HeadlessException;
import java.util.*;
import javax.print.*;
import javax.print.attribute.*;
import javax.print.attribute.standard.*;

public class PrintReasonsProbe {
    static final class Lookup extends PrintServiceLookup {
        public PrintService[] getPrintServices() {
            System.out.println("all");
            return new PrintService[0];
        }
        public PrintService[] getPrintServices(DocFlavor flavor, AttributeSet attrs) {
            System.out.println("filtered");
            return new PrintService[0];
        }
        public MultiDocPrintService[] getMultiDocPrintServices(DocFlavor[] flavors, AttributeSet attrs) {
            System.out.println("multi");
            return new MultiDocPrintService[0];
        }
        public PrintService getDefaultPrintService() { return null; }
    }
    public static void main(String[] args) throws Exception {
        JobStateReasons jobs = new JobStateReasons(4, 0.5f);
        System.out.println(jobs.add(JobStateReason.JOB_PRINTING));
        System.out.println(jobs.add(JobStateReason.JOB_PRINTING));
        JobStateReasons copy = new JobStateReasons(jobs);
        jobs.clear();
        System.out.println(copy.getName() + ":" + copy.size());
        try { copy.add(null); } catch (NullPointerException expected) { System.out.println("null job"); }
        PrinterStateReasons reasons = new PrinterStateReasons();
        Set<PrinterStateReason> errors = reasons.printerStateReasonSet(Severity.ERROR);
        System.out.println(reasons.getName() + ":" + errors.isEmpty());
        reasons.put(PrinterStateReason.MEDIA_JAM, Severity.ERROR);
        reasons.put(PrinterStateReason.MEDIA_EMPTY, Severity.WARNING);
        System.out.println(errors.size() + ":" + errors.contains(PrinterStateReason.MEDIA_JAM));
        Iterator<PrinterStateReason> it = errors.iterator();
        System.out.println(it.next().getName());
        try { it.remove(); } catch (UnsupportedOperationException expected) { System.out.println("read only"); }
        try { it.next(); } catch (NoSuchElementException expected) { System.out.println("exhausted"); }
        PrinterStateReasons snapshot = new PrinterStateReasons(reasons);
        System.out.println(reasons.put(PrinterStateReason.MEDIA_JAM, Severity.REPORT));
        System.out.println(errors.size() + ":" + snapshot.printerStateReasonSet(Severity.ERROR).size());
        try { reasons.put(null, Severity.WARNING); } catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { reasons.put(PrinterStateReason.MEDIA_JAM, null); } catch (NullPointerException e) { System.out.println(e.getMessage()); }
        DialogOwner owner = new DialogOwner(null);
        System.out.println(owner.getName() + ":" + (owner.getOwner() == null) + ":" + (owner.getCategory() == DialogOwner.class));
        try { ServiceUI.printDialog(null, 0, 0, null, null, null, null); }
        catch (HeadlessException expected) { System.out.println("headless"); }
        System.out.println(DocPrintJob.class.isAssignableFrom(CancelablePrintJob.class));
        System.out.println(ServiceUIFactory.class.getField("PANEL_UI").get(null));
        System.out.println(URIException.class.getField("URIOtherProblem").getInt(null));
        System.out.println(PrintServiceLookup.registerService(null));
        System.out.println(PrintServiceLookup.registerServiceProvider(new Lookup()));
        System.out.println(PrintServiceLookup.registerServiceProvider(new Lookup()));
        PrintServiceLookup.lookupPrintServices(null, null);
        PrintServiceLookup.lookupPrintServices(DocFlavor.BYTE_ARRAY.PDF, null);
        PrintServiceLookup.lookupMultiDocPrintServices(null, null);
    }
}
