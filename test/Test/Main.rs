pub fn Test_Main_thisIsNull() -> crate::UnknownType {
    crate::Value::Null
}

pub fn Test_Main_thisIsBoolean() -> crate::UnknownType {
    crate::Value::Bool(true)
}

pub fn Test_Main_thisIsNumber() -> crate::UnknownType {
    crate::Value::Number(12.0)
}

pub fn Test_Main_thisIsString() -> crate::UnknownType {
    crate::Value::String("foobar".to_owned())
}

pub fn Test_Main_thisIsArray() -> crate::UnknownType {
    crate::mk_array(vec![
        crate::Value::String("foo".to_owned()),
        crate::Value::String("bar".to_owned()),
    ])
}

pub fn Test_Main_thisIsObject() -> crate::UnknownType {
    let object = Purs_Foreign_Object::Object::from_entries(vec![(
        "foo".to_owned(),
        crate::Value::String("bar".to_owned()),
    )]);
    crate::Value::Class(std::rc::Rc::new(std::rc::Rc::new(object)))
}

pub fn Test_Main_thisIsInvalidString() -> String {
    "\\\x0cfff".to_owned()
}
