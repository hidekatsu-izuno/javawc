import java.awt.HeadlessException;
import java.awt.print.*;
import java.io.IOException;

public class AwtPrintProbe implements Printable {
    public int print(java.awt.Graphics g, PageFormat page, int i) { return NO_SUCH_PAGE; }
    public static void main(String[] args) throws Exception {
        Paper paper = new Paper();
        System.out.println((int)paper.getWidth() + "x" + (int)paper.getHeight()
                + "/" + (int)paper.getImageableWidth() + "x" + (int)paper.getImageableHeight());
        paper.setSize(120, 200);
        paper.setImageableArea(10, 30, 70, 130);
        PageFormat format = new PageFormat();
        format.setPaper(paper);
        paper.setSize(0, 0);
        format.getPaper().setSize(1, 1);
        for (int orientation = 0; orientation <= 2; orientation++) {
            format.setOrientation(orientation);
            System.out.print((int)format.getWidth() + "x" + (int)format.getHeight() + "/" +
                    (int)format.getImageableX() + "," + (int)format.getImageableY() + "/" +
                    (int)format.getImageableWidth() + "x" + (int)format.getImageableHeight());
            for (double m : format.getMatrix()) System.out.print(" " + (int)m);
            System.out.println();
        }
        try { format.setOrientation(-1); }
        catch (IllegalArgumentException e) { System.out.println("orientation"); }
        PageFormat copy = (PageFormat) format.clone();
        copy.setOrientation(PageFormat.PORTRAIT);
        Book book = new Book();
        AwtPrintProbe painter = new AwtPrintProbe();
        book.append(painter, copy, 2);
        book.append(painter, copy);
        book.setPage(1, painter, format);
        Pageable pages = book;
        System.out.println(pages.getNumberOfPages() + "/" + pages.getPageFormat(1).getOrientation()
                + "/" + (pages.getPrintable(2) == painter) + "/" + (pages.getPageFormat(0) == copy));
        try { book.getPrintable(3); }
        catch (IndexOutOfBoundsException e) { System.out.println("bounds"); }
        PrinterJob job = PrinterJob.getPrinterJob();
        job.setPageable(book);
        job.setCopies(3);
        job.setJobName("probe");
        job.cancel();
        System.out.println(job.getJobName() + "/" + job.getCopies() + "/" + job.isCancelled());
        System.out.println(job.defaultPage().getOrientation());
        try { job.printDialog(); }
        catch (HeadlessException expected) { System.out.println("headless"); }
        IOException cause = new IOException("failure");
        PrinterIOException error = new PrinterIOException(cause);
        System.out.println(error.getCause() == cause && error.getIOException() == cause);
        System.out.println(new PrinterAbortException("aborted").getMessage());
    }
}
