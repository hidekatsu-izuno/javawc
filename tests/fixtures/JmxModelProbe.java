import java.util.Arrays;
import javax.management.*;
import javax.management.modelmbean.*;

public class JmxModelProbe {
    private static void invalid(DescriptorSupport descriptor, String name, Object value) {
        try {
            descriptor.setField(name, value);
            System.out.println("unexpected success");
        } catch (RuntimeOperationsException e) {
            System.out.println(e.getTargetException().getClass().getName());
        }
    }

    private static void descriptors() throws MBeanException {
        DescriptorSupport d = new DescriptorSupport("Name=Widget", "descriptorType=mbean", "mode=a=b", null, "");
        System.out.println(d.isValid() + "/" + d.getFieldValue("NAME"));
        System.out.println(Arrays.toString(d.getFieldNames()));
        System.out.println(Arrays.toString(d.getFieldValues("mode", "", null, "missing")));
        System.out.println(Arrays.toString(d.getFieldValues((String[]) null)));
        DescriptorSupport copy = new DescriptorSupport(d);
        DescriptorSupport clone = (DescriptorSupport) copy.clone();
        clone.removeField("NAME");
        System.out.println(clone.isValid() + "/" + copy.equals(d));
        ImmutableDescriptor frozen = new ImmutableDescriptor(d.getFields());
        System.out.println(d.equals(frozen) + "/" + frozen.equals(d) + "/" + (d.hashCode() == frozen.hashCode()));
        MBeanFeatureInfo info = new MBeanFeatureInfo("feature", "description", d);
        d.setField("mode", "changed");
        info.getDescriptor().removeField("mode");
        System.out.println(info.getDescriptor().getFieldValue("mode"));
        d.setFields(new String[]{"visibility", "severity", "currencyTimeLimit", "log"},
                    new Object[]{1, "6", -1L, true});
        invalid(d, "visibility", 0);
        invalid(d, "severity", "7");
        invalid(d, "currencyTimeLimit", "bad");
        invalid(d, "name", "");
        invalid(d, "log", "maybe");
        System.out.println(d.isValid() + "/" + d);
        d.setField("currencyTimeLimit", 1.5);
        System.out.println(d.isValid());
        try {
            new DescriptorSupport(0);
        } catch (RuntimeOperationsException e) {
            System.out.println(e.getTargetException().getClass().getName());
        }
    }

    public int getCount() { return 1; }
    public void setCount(int count) {}

    private static void features() throws Exception {
        ModelMBeanAttributeInfo a = new ModelMBeanAttributeInfo("Count", "int", "items", true, true, false);
        ModelMBeanOperationInfo op = new ModelMBeanOperationInfo("read", "read items",
                new MBeanParameterInfo[]{new MBeanParameterInfo("key", "int", "key")},
                "int", MBeanOperationInfo.INFO);
        ModelMBeanConstructorInfo ctor = new ModelMBeanConstructorInfo("Widget", "build", null);
        ModelMBeanNotificationInfo notice = new ModelMBeanNotificationInfo(
                new String[]{"one", "two"}, "Event", "updates");
        for (DescriptorAccess feature : new DescriptorAccess[]{a, op, ctor, notice}) {
            System.out.println(feature);
            Descriptor d = feature.getDescriptor();
            d.setField("displayName", "custom");
            System.out.println(feature.getDescriptor().getFieldValue("displayName"));
            feature.setDescriptor(d);
            d.setField("name", "wrong");
            try {
                feature.setDescriptor(d);
                throw new AssertionError();
            } catch (RuntimeOperationsException e) {
                System.out.println(e.getMessage() + "/" + e.getTargetException().getMessage());
            }
            System.out.println(feature.getDescriptor());
        }
        System.out.println(a.clone());
        System.out.println(ctor.clone());
        System.out.println(new ModelMBeanConstructorInfo("Widget", "build", op.getSignature()));
        System.out.println(new ModelMBeanOperationInfo("empty", "no arguments", null,
                "void", MBeanOperationInfo.ACTION));
        System.out.println(new ModelMBeanNotificationInfo(new String[0], "Empty", "empty"));
        System.out.println(op.clone());
        System.out.println(notice.clone());
        a.setDescriptor(null);
        System.out.println(new ModelMBeanAttributeInfo(a));
        DescriptorSupport role = new DescriptorSupport("name=READ", "descriptorType=operation", "role=getter");
        op.setDescriptor(role);
        System.out.println(new ModelMBeanOperationInfo(op));
        for (String field : new String[]{"role", "targetType"}) {
            Descriptor invalid = op.getDescriptor();
            invalid.setField(field, field.equals("role") ? "constructor" : Integer.valueOf(1));
            try {
                op.setDescriptor(invalid);
                throw new AssertionError();
            } catch (RuntimeOperationsException e) {
                System.out.println(e.getMessage());
            }
        }
        Class<JmxModelProbe> cls = JmxModelProbe.class;
        System.out.println(new ModelMBeanAttributeInfo("Count", "count",
                cls.getMethod("getCount"), cls.getMethod("setCount", int.class)));
        System.out.println(new ModelMBeanOperationInfo("read", cls.getMethod("getCount")));
        System.out.println(new ModelMBeanConstructorInfo("new", cls.getConstructor()));
    }

    public static class Code {
        private final String value;
        public Code(String value) {
            if (value.isEmpty()) throw new IllegalArgumentException("empty");
            this.value = value;
        }
        public String toString() { return value; }
    }

    private static void xml() throws Exception {
        DescriptorSupport source = new DescriptorSupport("name=widget", "descriptorType=mbean");
        source.setField("special", "a b\t\n\r\f\"<>&='日本語 &amp; &#32;");
        source.setField("empty", "");
        source.setField("literal", "(null)");
        source.setField("nil", null);
        source.setField("severity", 4);
        source.setField("enabled", true);
        source.setField("sequence", Long.MAX_VALUE);
        source.setField("ratio", -0.25f);
        source.setField("weight", 2.5d);
        source.setField("small", (byte)-1);
        source.setField("medium", (short)315);
        source.setField("code", new Code("x/y & (z)"));
        String xml = source.toXMLString();
        System.out.println(xml);
        DescriptorSupport parsed = new DescriptorSupport(xml);
        System.out.println(parsed.toXMLString().equals(xml));
        for (String name : parsed.getFieldNames()) {
            Object value = parsed.getFieldValue(name);
            System.out.println(name + "/" + (value == null ? "null" : value.getClass().getName() + "/" + value));
        }
        System.out.println(new DescriptorSupport("<descriptor></descriptor>").toXMLString());
        System.out.println(new DescriptorSupport("<Descriptor><FIELD VALUE=\"(text)\" NAME=\"x\"></FIELD>"
                + "<field name=\"y\" value=\"&amp;lt;&unknown;\"></field></Descriptor>").toXMLString());
        for (String field : new String[]{"bad", "bad=\"field\"", "name=\"a\" value=unquoted",
                "name=\"a\" value=\"(missing.Type/v)\"",
                "name=\"a\" value=\"(JmxModelProbe$Code/)\""}) {
            try {
                new DescriptorSupport("<Descriptor><field " + field + "></field></Descriptor>");
                throw new AssertionError(field);
            } catch (XMLParseException e) {
                System.out.println(e.getMessage());
            }
        }
        try { new DescriptorSupport("invalid"); }
        catch (XMLParseException e) { System.out.println(e.getMessage()); }
        try { new DescriptorSupport((String)null); }
        catch (RuntimeOperationsException e) { System.out.println(e.getMessage()); }
        source.setField("bad", new Object());
        try { source.toXMLString(); }
        catch (RuntimeOperationsException e) {
            System.out.println(e.getMessage() + "/" + e.getTargetException().getMessage());
        }
    }

    private static void metadata() throws Exception {
        ModelMBeanInfoSupport empty = new ModelMBeanInfoSupport("Widget", "demo", null, null, null, null);
        System.out.println(empty.getAttributes().getClass().getName());
        System.out.println(empty.getDescriptors("operation").length + "/" + empty.getDescriptor());
        empty.setDescriptors(new Descriptor[0]);
        ModelMBeanAttributeInfo attribute = new ModelMBeanAttributeInfo(
                "Count", "int", "size", true, false, false);
        ModelMBeanConstructorInfo constructor = new ModelMBeanConstructorInfo("Widget", "new", null);
        ModelMBeanOperationInfo first = new ModelMBeanOperationInfo(
                "Count", "first", null, "int", MBeanOperationInfo.INFO);
        ModelMBeanOperationInfo second = new ModelMBeanOperationInfo("Count", "second",
                new MBeanParameterInfo[]{new MBeanParameterInfo("delta", "int", "value")},
                "int", MBeanOperationInfo.ACTION);
        ModelMBeanNotificationInfo event = new ModelMBeanNotificationInfo(
                new String[]{"change"}, "Changed", "updated");
        Descriptor bean = new DescriptorSupport("name=alias", "descriptorType=MBean");
        ModelMBeanInfoSupport info = new ModelMBeanInfoSupport("Widget", "demo",
                new ModelMBeanAttributeInfo[]{attribute}, new ModelMBeanConstructorInfo[]{constructor},
                new ModelMBeanOperationInfo[]{first, second}, new ModelMBeanNotificationInfo[]{event}, bean);
        ModelMBeanInfo view = info;
        bean.setField("displayName", "external");
        System.out.println(view.getClassName() + "/" + view.getDescription() + "/" + view.getMBeanDescriptor());
        System.out.println(info.getDescriptor("Count") + "/" + info.getDescriptor("count"));
        System.out.println(info.getDescriptor("Widget") + "/" + info.getDescriptor("Changed"));
        System.out.println(info.getDescriptor("missing", "attribute") + "/" + info.getDescriptor("ignored", "MBEAN"));
        System.out.println(view.getOperation("Count").getDescription() + "/" + info.getConstructor("Widget"));
        System.out.println(view.getAttribute("Count") == attribute);
        System.out.println(view.getNotification("Changed") == event);
        for (String kind : new String[]{null, "", "ALL", "mbean", "Attribute", "operation",
                "constructor", "notification"}) {
            System.out.println(kind + "/" + Arrays.toString(view.getDescriptors(kind)));
        }
        view.getMBeanDescriptor().setField("displayName", "detached");
        System.out.println(info.getDescriptor());
        view.getDescriptors("mbean")[0].setField("displayName", "shared");
        System.out.println(info.getDescriptor());
        Descriptor update = first.getDescriptor();
        update.setField("displayName", "overloads");
        view.setDescriptor(update, "");
        System.out.println(first.getDescriptor() + "/" + second.getDescriptor());
        Descriptor ctor = constructor.getDescriptor();
        ctor.setField("displayName", "factory");
        info.setDescriptor(ctor, "Constructor");
        System.out.println(info.getDescriptor("Widget", "constructor") + "/" + constructor.getDescriptor());
        ModelMBeanInfoSupport copy = (ModelMBeanInfoSupport) info.clone();
        ModelMBeanInfoSupport copied = new ModelMBeanInfoSupport(view);
        info.setMBeanDescriptor(null);
        info.getAttributes()[0] = null;
        System.out.println(info.getDescriptor() + "/" + copy.getDescriptor() + "/" + copied.getDescriptor());
        DescriptorSupport changed = new DescriptorSupport("name=Count", "descriptorType=attribute", "displayName=new");
        DescriptorSupport missing = new DescriptorSupport("name=missing", "descriptorType=attribute");
        for (int i = 0; i < 12; i++) {
            try {
                switch (i) {
                    case 0: info.setDescriptors(new DescriptorSupport[]{changed, missing}); break;
                    case 1: info.setDescriptors(null); break;
                    case 2: info.getDescriptors("unknown"); break;
                    case 3: info.getDescriptor("Count", ""); break;
                    case 4: info.getDescriptor((String)null); break;
                    case 5: info.setDescriptor(changed, "unknown"); break;
                    case 6: info.getAttribute(null); break;
                    case 7: info.getOperation(null); break;
                    case 8: info.getConstructor(null); break;
                    case 9: info.getNotification(null); break;
                    case 10: info.setMBeanDescriptor(changed); break;
                    case 11: info.setDescriptor(null, null); break;
                }
                throw new AssertionError(i);
            } catch (RuntimeOperationsException e) {
                System.out.println(i + "/" + e.getMessage() + "/" + e.getTargetException().getMessage());
            }
        }
        System.out.println(copy.getDescriptor("Count") + "/" + info.getDescriptor("Count"));
    }

    private static void required() throws Exception {
        RequiredModelMBean bean = new RequiredModelMBean();
        DynamicMBean dynamic = bean;
        System.out.println(dynamic.getMBeanInfo().getClassName() + "/" + dynamic.getMBeanInfo().getDescription());
        NotificationEmitter emitter = bean;
        System.out.println(Arrays.toString(emitter.getNotificationInfo()));
        ModelMBeanNotificationInfo event = new ModelMBeanNotificationInfo(
                new String[]{"custom"}, "GENERIC", "overridden");
        ModelMBeanInfoSupport info = new ModelMBeanInfoSupport("Widget", "demo", null, null, null,
                new ModelMBeanNotificationInfo[]{event});
        ModelMBean model = new RequiredModelMBean(info);
        info.setMBeanDescriptor(new DescriptorSupport("descriptorType=mbean", "name=modified"));
        System.out.println(model.getMBeanInfo().getDescriptor());
        System.out.println(model.getMBeanInfo() == model.getMBeanInfo());
        System.out.println(Arrays.toString(model.getNotificationInfo()));
        model.setManagedResource(null, "OBJECTREFERENCE");
        model.setManagedResource(new Object(), "objectReference");
        for (String type : new String[]{null, "invalid"}) {
            try {
                model.setManagedResource(null, type);
                throw new AssertionError();
            } catch (InvalidTargetObjectTypeException e) {
                System.out.println(e.getMessage());
            }
        }
        PersistentMBean persistent = model;
        for (int i = 0; i < 2; i++) {
            try {
                if (i == 0) persistent.load();
                else persistent.store();
                throw new AssertionError();
            } catch (MBeanException e) {
                System.out.println(e.getMessage() + "/" + e.getTargetException() + "/" + (e.getCause() == e.getTargetException()));
            }
        }
        MBeanRegistration registration = bean;
        try {
            registration.preRegister(null, null);
            throw new AssertionError();
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
        ObjectName name = new ObjectName("test:type=Widget");
        System.out.println(registration.preRegister(null, name) == name);
        registration.postRegister(false);
        bean.setModelMBeanInfo(info);
        registration.postRegister(true);
        for (ModelMBeanInfo candidate : new ModelMBeanInfo[]{null, info}) {
            try {
                bean.setModelMBeanInfo(candidate);
                throw new AssertionError();
            } catch (RuntimeOperationsException e) {
                System.out.println(e.getMessage() + "/" + e.getTargetException());
            }
        }
        registration.preDeregister();
        registration.postDeregister();
        bean.setModelMBeanInfo(info);
        System.out.println(bean.getMBeanInfo().getDescriptor());
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        System.out.println(server.registerMBean(bean, name).getClassName());
        System.out.println(server.getMBeanInfo(name).getDescription());
        try {
            bean.setModelMBeanInfo(info);
            throw new AssertionError();
        } catch (RuntimeOperationsException e) {
            System.out.println(e.getTargetException());
        }
        server.unregisterMBean(name);
        bean.setModelMBeanInfo(info);
    }

    private static void delivery() throws Exception {
        ModelMBeanAttributeInfo count = new ModelMBeanAttributeInfo("Count", "int", "size", true, true, false);
        ModelMBeanAttributeInfo label = new ModelMBeanAttributeInfo("Label", "java.lang.String", "label", true, true, false);
        RequiredModelMBean bean = new RequiredModelMBean(new ModelMBeanInfoSupport("Widget", "demo",
                new ModelMBeanAttributeInfo[]{count, label}, null, null, null));
        NotificationListener listener = (event, handback) -> {
            System.out.println(handback + "/" + event.getType() + "/" + event.getSequenceNumber()
                    + "/" + event.getMessage() + "/" + (event.getSource() == bean));
            if (event instanceof AttributeChangeNotification) {
                AttributeChangeNotification change = (AttributeChangeNotification) event;
                System.out.println(change.getAttributeName() + "/" + change.getAttributeType()
                        + "/" + change.getOldValue() + "/" + change.getNewValue());
            }
        };
        AttributeChangeNotificationFilter filter = new AttributeChangeNotificationFilter();
        AttributeChangeNotification event = new AttributeChangeNotification(bean, 3, 120, "changed",
                "Count", "int", 4, 5);
        filter.enableAttribute("Count");
        filter.enableAttribute("Count");
        System.out.println(filter.getEnabledAttributes() + "/" + filter.isNotificationEnabled(event)
                + "/" + filter.isNotificationEnabled(new Notification(AttributeChangeNotification.ATTRIBUTE_CHANGE, bean, 0)));
        filter.disableAttribute("Count");
        System.out.println(filter.isNotificationEnabled(event));
        filter.getEnabledAttributes().add("Label");
        ModelMBean model = bean;
        model.addNotificationListener(listener, null, "general");
        model.addNotificationListener(listener, filter, "filtered");
        model.addAttributeChangeNotificationListener(listener, null, "all");
        model.addAttributeChangeNotificationListener(listener, "Count", "count");
        model.sendNotification("hello");
        model.sendAttributeChangeNotification(event);
        model.sendAttributeChangeNotification(new Attribute("Label", null), new Attribute("Label", "new"));
        model.sendAttributeChangeNotification(new Attribute("Count", 5), new Attribute("Count", "6"));
        model.removeAttributeChangeNotificationListener(listener, "Count");
        model.sendAttributeChangeNotification(new Attribute("Label", null), new Attribute("Label", null));
        bean.removeNotificationListener(listener, filter, "filtered");
        model.sendAttributeChangeNotification(new Attribute("Label", "last"), new Attribute("Label", null));
        model.removeNotificationListener(listener);
        model.sendNotification("ignored");
        filter.disableAllAttributes();
        System.out.println(filter.getEnabledAttributes().size());
        for (int i = 0; i < 10; i++) {
            try {
                switch (i) {
                    case 0: model.addNotificationListener(null, null, null); break;
                    case 1: model.removeNotificationListener(null); break;
                    case 2: model.sendNotification((String) null); break;
                    case 3: model.sendNotification((Notification) null); break;
                    case 4: model.sendAttributeChangeNotification(null); break;
                    case 5: model.sendAttributeChangeNotification(new Attribute("x", 1), new Attribute("y", 2)); break;
                    case 6: model.sendAttributeChangeNotification(null, null); break;
                    case 7: model.addAttributeChangeNotificationListener(listener, "x", null); break;
                    case 8: model.removeAttributeChangeNotificationListener(listener, "x"); break;
                    case 9: filter.enableAttribute(null); break;
                }
                throw new AssertionError(i);
            } catch (RuntimeOperationsException e) {
                System.out.println(i + "/" + e.getMessage() + "/" + e.getTargetException());
            } catch (IllegalArgumentException | ListenerNotFoundException e) {
                System.out.println(i + "/" + e.getMessage());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        delivery();
        required();
        metadata();
        xml();
        features();
        descriptors();
        Exception cause = new IllegalArgumentException("bad");
        Exception[] errors = {
            new XMLParseException(), new XMLParseException("tag"), new XMLParseException(cause, "tag"),
            new InvalidTargetObjectTypeException(), new InvalidTargetObjectTypeException("type"),
            new InvalidTargetObjectTypeException(cause, "type"), new InvalidTargetObjectTypeException(null, "type")
        };
        for (Exception e : errors) System.out.println(e.getMessage() + "/" + e.getCause());
        System.out.println(ModelMBeanInfo.class.isInterface());
        System.out.println(ModelMBeanNotificationBroadcaster.class.isAssignableFrom(ModelMBean.class));
    }
}
