mod generated;
mod types;

pub use types::*;

macro_rules! bindgen_serde_wrapper {
    ($ts_name:literal, $js_ident:ident, $rs_path:ty) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        unsafe extern "C" {
            #[wasm_bindgen(typescript_type = $ts_name)]
            pub type $js_ident;
        }

        impl $js_ident {
            pub fn try_into_rs(self) -> Result<$rs_path, wasm_bindgen::JsValue> {
                let value: wasm_bindgen::JsValue = self.into();
                serde_wasm_bindgen::from_value(value).map_err(|e| {
                    wasm_bindgen::JsValue::from_str(&format!(
                        "Failed to deserialize {}: {:?}",
                        stringify!($rs_path),
                        e
                    ))
                })
            }

            pub fn try_from_rs(tp: &$rs_path) -> Result<Self, wasm_bindgen::JsValue> {
                serde_wasm_bindgen::to_value(tp)
                    .map(|value| wasm_bindgen::JsCast::unchecked_into::<Self>(value))
                    .map_err(|e| {
                        wasm_bindgen::JsValue::from_str(&format!(
                            "Failed to serialize {}: {:?}",
                            stringify!($rs_path),
                            e
                        ))
                    })
            }
        }
    };
}

bindgen_serde_wrapper!("Cache", JsCache, types::Cache);
bindgen_serde_wrapper!("DataType", JsDataType, types::DataType);
bindgen_serde_wrapper!("Table", JsTable, types::Table);
bindgen_serde_wrapper!("Column", JsColumn, types::Column);
bindgen_serde_wrapper!("Function", JsFunction, types::Function);
bindgen_serde_wrapper!("FuncReturnType", JsFuncReturnType, types::FuncReturnType);
bindgen_serde_wrapper!("DialectKind", JsDialectKind, types::DialectKind);
bindgen_serde_wrapper!("LspServerConfig", JsLspServerConfig, types::LspServerConfig);
bindgen_serde_wrapper!(
    "IntrospectionQueries",
    JsIntrospectionQueries,
    types::IntrospectionQueries
);
