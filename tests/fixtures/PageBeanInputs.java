package fixture;

public final class PageBeanInputs extends PageBean {
    private String[] items;
    public void setItems(String[] values) { items = values; }
    public String[] getItems() { return items; }
    public String getSummary() { return java.util.Arrays.toString(items); }
}
