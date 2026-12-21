import java.awt.JobAttributes;
import java.awt.JobAttributes.*;

public class JobAttributesProbe {
    private static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    private static void invalid(Runnable action) {
        try {
            action.run();
            throw new AssertionError();
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }

    private static void print(JobAttributes j) {
        System.out.println(j);
        System.out.println(j.hashCode());
    }

    public static void main(String[] args) {
        JobAttributes defaults = new JobAttributes();
        check(defaults.getDefaultSelection() == DefaultSelectionType.ALL);
        check(defaults.getDestination() == DestinationType.PRINTER);
        check(defaults.getDialog() == DialogType.NATIVE);
        check(defaults.getSides() == SidesType.ONE_SIDED);
        check(defaults.getMultipleDocumentHandling() ==
              MultipleDocumentHandlingType.SEPARATE_DOCUMENTS_UNCOLLATED_COPIES);
        print(defaults);
        defaults.setMinPage(3);
        defaults.setToPage(8);
        print(defaults);
        defaults.setFromPage(5);
        print(defaults);

        int[][] pages = {{3, 5}, {8, 9}};
        JobAttributes j = new JobAttributes(2, DefaultSelectionType.RANGE, DestinationType.FILE,
            DialogType.NONE, "file.ps", 10, 2,
            MultipleDocumentHandlingType.SEPARATE_DOCUMENTS_COLLATED_COPIES,
            pages, "printer", SidesType.TWO_SIDED_LONG_EDGE);
        pages[0][0] = 4;
        j.getPageRanges()[1][1] = 10;
        check(j.getPageRanges()[0][0] == 3 && j.getPageRanges()[1][1] == 9);
        print(j);
        JobAttributes copy = new JobAttributes(j);
        JobAttributes clone = (JobAttributes) j.clone();
        copy.setPageRanges(new int[][]{{3, 5}, {8, 9}});
        copy.setPrinter(new String("printer"));
        check(copy.equals(j) && clone.equals(j) && !j.equals(null) && !j.equals("test"));
        invalid(() -> j.setCopies(0));
        invalid(() -> j.setFromPage(1));
        invalid(() -> j.setToPage(11));
        invalid(() -> j.setMinPage(12));
        invalid(() -> j.setMaxPage(1));
        invalid(() -> j.setSides(null));
        invalid(() -> j.setDefaultSelection(null));
        invalid(() -> j.setDestination(null));
        invalid(() -> j.setDialog(null));
        invalid(() -> j.setMultipleDocumentHandling(null));
        invalid(() -> j.setPageRanges(null));
        invalid(() -> j.setPageRanges(new int[0][]));
        invalid(() -> j.setPageRanges(new int[][]{null}));
        invalid(() -> j.setPageRanges(new int[][]{{4}}));
        invalid(() -> j.setPageRanges(new int[][]{{4,3}}));
        invalid(() -> j.setPageRanges(new int[][]{{4,6},{6,8}}));
        invalid(() -> j.setPageRanges(new int[][]{{1,3}}));
        invalid(() -> j.setPageRanges(new int[][]{{7,11}}));
        check(j.equals(copy));
        j.setPageRanges(new int[][]{{4, 7}});
        check(!j.equals(copy) && copy.equals(clone));
        j.setDefaultSelection(DefaultSelectionType.SELECTION);
        j.setDialog(DialogType.COMMON);
        j.setSides(SidesType.TWO_SIDED_SHORT_EDGE);
        j.setFromPage(6);
        invalid(() -> j.setToPage(5));
        print(j);
        j.setCopiesToDefault();
        j.setMultipleDocumentHandlingToDefault();
        j.setSidesToDefault();
        print(j);
        j.set(copy);
        check(j.equals(clone));
    }
}
