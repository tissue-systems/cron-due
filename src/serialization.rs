use crate::Schedule;
use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};

impl Serialize for Schedule {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Schedule {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }
}

#[test]
fn round_trip() {
    let job: Schedule = "@daily".parse().unwrap();
    let json = serde_json::to_string(&job).unwrap();
    assert_eq!(json, r#""@daily""#);
    assert_eq!(serde_json::from_str::<Schedule>(&json).unwrap(), job);
    assert!(serde_json::from_str::<Schedule>(r#""@reboot""#).is_err());
}
